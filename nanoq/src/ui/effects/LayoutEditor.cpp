// The layout designer (LayoutEditor.h), the shell's side: opening it on a layout, a copy or a new
// one; closing it; following the engine's answers; drawing the draft; editing it, with undo; and
// the zoom, as the web UI's layoutDesigner.ts does. The commands are LayoutEditorActions.cpp's, and
// how it is all laid out LayoutEditorFrame.cpp's.
//
// Where it goes past the web's: the controls play the effect in preview, every kind of element
// can be copied, pasted and duplicated, a new control goes where there is room, the canvas opens
// fitted to the window, a save keeps the designer open, and a saved layout is the one the effect
// then shows (a rule choosing another would hide it).

#include "ui/effects/LayoutEditor.h"
#include "ui/effects/LayoutFonts.h"

#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/EffectLayouts.h"
#include "uiclient/NodeLabels.h"

#include <set>
#include <utility>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using layout_edit::Kind;
using layout_edit::Ref;

namespace
{
/// What the standard controls are drawn from: the draft without what is drawn round them, so
/// moving a text or the controls themselves does not build them again.
std::string StandardControlsKey(const nlohmann::json& draft)
{
    nlohmann::json key = nlohmann::json::object();

    for (const auto& [name, value] : draft.items())
    {
        static const std::set<std::string> kRound = {"name",        "overlays",         "textLabels",
                                                     "backgrounds", "controls",         "defaultControlsOffset",
                                                     "modifiedAt",  "thumbnailDataUrl", "requiresCapabilities",
                                                     "gridSize",    "version"};

        if (kRound.count(name) == 0)
        {
            key[name] = value;
        }
    }

    return key.dump();
}
} // namespace

std::vector<std::string> LayoutLibraryNames(const LayoutLibrary& library, const std::string& effectType,
                                            const std::string& blendId)
{
    std::vector<std::string> names;

    for (const auto* entry : AvailableLayoutEntries(library, effectType, blendId))
    {
        names.push_back(entry->layout.name);
    }

    return names;
}

void Shell::OpenLayoutEditor(const std::string& nodeId, LayoutEditorStart start, const std::string& layoutId)
{
    const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;

    if (node == nullptr || mLayoutEditor)
    {
        return;
    }

    OpenLayoutEditorForEffectType(node->type, start, layoutId, nodeId);

    if (mLayoutEditor)
    {
        mLayoutEditor->lastNodeEnabled = node->enabled;
    }
}

void Shell::OpenLayoutEditorForEffectType(const std::string& effectType, LayoutEditorStart start,
                                          const std::string& layoutId, const std::string& targetNodeId)
{
    const auto* node = !targetNodeId.empty() && mState.activePreset ? mState.activePreset->graph.FindNode(targetNodeId)
                                                                    : SelectedNode();

    if (node != nullptr && node->type != effectType)
    {
        node = nullptr;
    }

    if (effectType.empty() || mLayoutEditor)
    {
        return;
    }

    auto st = std::make_shared<LayoutEditorState>();
    st->nodeId = node != nullptr ? node->id : kLayoutStandInId;
    st->presetId = mState.activePresetId;
    // Opened from a list of layouts, it is not the effect's choice of one that is being made.
    st->fromEffect = node != nullptr && !targetNodeId.empty();
    st->effectType = effectType;
    st->blendId = node != nullptr ? LayoutBlendId(*node) : std::string();
    const auto* type = mState.FindEffectType(effectType);
    // A layout belongs to the effect type (or the blend), never to the model a node happens to
    // have loaded: named as the web's designer names it, the type and then the blend.
    st->effectName = type != nullptr && !type->name.empty() ? type->name : effectType;

    if (!st->blendId.empty())
    {
        const auto blend = std::find_if(mState.blends.begin(), mState.blends.end(),
                                        [&](const auto& b) { return b.id == st->blendId; });
        st->effectName +=
            " \xE2\x80\x94 " + (blend != mState.blends.end() && !blend->name.empty() ? blend->name : st->blendId);
    }

    const auto now = LayoutNowIso();
    const auto names = LayoutLibraryNames(mState.layouts.library, st->effectType, st->blendId);

    if (start == LayoutEditorStart::New)
    {
        // Its knobs and switches, the advanced ones left for the user to add: a reverb with forty
        // parameters would otherwise open as a wall of knobs.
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

        auto name = st->effectName;
        int n = 2;

        while (std::find(names.begin(), names.end(), name) != names.end())
        {
            name = st->effectName + " " + std::to_string(n++);
        }

        st->draft = layout_edit::NewLayout(st->effectType, st->blendId, name, params, now);
    }
    else
    {
        const auto raw = mState.layouts.rawLayouts.find(layoutId);

        if (raw == mState.layouts.rawLayouts.end())
        {
            ShowToast(Tr("layouts.thatLayoutIsNotIn"), "", true);
            return;
        }

        const auto entries = AvailableLayoutEntries(mState.layouts.library, st->effectType, st->blendId);
        const auto entry =
            std::find_if(entries.begin(), entries.end(), [&](const auto* e) { return e->layoutId == layoutId; });
        const bool factory = entry != entries.end() && (*entry)->isFactory;

        if (start == LayoutEditorStart::Duplicate || factory)
        {
            // A factory layout is never written over: editing one makes a copy of the user's own,
            // as the web's designer forks it on opening.
            st->draft = layout_edit::CopyOfLayout(raw->second, names, now);
            st->fromFactory = factory && start == LayoutEditorStart::Edit;
        }
        else
        {
            st->draft = raw->second;
            st->inLibrary = true;
        }
    }

    layout_edit::Normalize(st->draft);
    st->draft["effectType"] = st->effectType;

    if (!st->blendId.empty())
    {
        st->draft["blendId"] = st->blendId;
    }

    st->savedDump = st->draft.dump();
    st->layoutsRevision = mState.layouts.revision;
    st->imageSerial = mState.layouts.lastImagePick.serial;
    st->exportSerial = mState.layouts.lastExport.serial;
    st->importSerial = mState.layouts.lastImport.serial;
    st->lastNodeEnabled = node != nullptr ? node->enabled : true;
    mSession.Client().RequestLayoutImages();

    while (mOverlay)
    {
        CloseOverlay();
    }

    CloseDropdown();
    mLayoutEditor = st;

    LayoutEditorCanvas::Hooks hooks;
    hooks.select = [this](const Ref& ref) { SelectLayoutElement(ref); };
    hooks.changed = [this] {
        if (mLayoutEditor)
        {
            mLayoutEditor->canvasDirty = true;
            mLayoutEditor->chromeDirty = true;
        }
    };
    hooks.committed = [this](const nlohmann::json& before) {
        if (const auto st = mLayoutEditor)
        {
            st->history.Record(before, {}, UiSession::Now());
            st->history.Break();
            st->panelDirty = st->layersDirty = st->chromeDirty = st->canvasDirty = true;
        }
    };
    hooks.label = [this](const Ref& ref, const std::string& text) {
        EditLayoutDraft(
            {},
            [&](nlohmann::json& d) {
                auto* label = layout_edit::Find(d, ref);
                const bool changed = label != nullptr && label->value("text", std::string()) != text;

                if (changed)
                {
                    (*label)["text"] = text;
                }

                return changed;
            },
            true);
    };
    hooks.menu = [this](const Ref& ref, el::point at) { OpenLayoutElementMenu(ref, at); };
    hooks.key = [this](const el::key_info& k) { return LayoutEditorKey(k); };
    hooks.zoom = [this](double zoom, bool fitted) { SetLayoutEditorZoom(zoom, fitted); };
    mLayoutCanvas = std::make_shared<LayoutEditorCanvas>(mTheme, st, hooks);

    st->nameField = BuildLayoutNameField();
    mLayoutFrameSlot = MakeSlot();

    // The face takes every click, so nothing under the designer hears one. It has its keys as a
    // page does: a click that ends a field puts the caret in no other.
    // In the small layouts the navigation is left free beside it.
    const auto area = [this](const el::rect& bounds) { return mWide ? bounds : PageArea(true); };
    auto layer =
        KeyLayer(std::make_shared<PlacedElement>(
                     area, Over(mLayoutFrameSlot, el::share(Surface(mTheme.ModalBg(), mTheme.ModalBg(), 0.0f)))),
                 false);
    std::static_pointer_cast<KeyRouter>(layer)->area = area;
    // Saving works from a field too, with what is typed in it.
    std::static_pointer_cast<KeyRouter>(layer)->onTypingKey = [this](const el::key_info& k) {
        return k.key == el::key_code::s && LayoutEditorKey(k);
    };
    mLayoutEditorLayer = layer;
    mSession.View().add(mLayoutEditorLayer);
    SyncLayoutEditor();

    if (st->fromFactory)
    {
        ShowToast(Tr("layouts.editingACopy"), Tr("layouts.factoryLayoutsStayAsThey"), false);
    }
}

void Shell::CloseLayoutEditor(bool ask)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    CommitLayoutField();

    if (ask && st->Unsaved())
    {
        const auto name = st->draft.value("name", std::string());
        const bool named = name.find_first_not_of(" \t") != std::string::npos;
        AskToSave(
            Tr("presets.saveTheChangesTo", {{"name", named ? name : std::string(Tr("layouts.thisLayout"))}}),
            [this, st] {
                // Closes once the engine has it, and stays open if it cannot be saved.
                st->closeOnceSaved = true;
                SaveLayoutDraft();
            },
            [this] { CloseLayoutEditor(false); });
        return;
    }

    RemoveLayer(std::exchange(mLayoutEditorLayer, nullptr));
    mLayoutEditor.reset();
    mLayoutCanvas.reset();

    for (auto* slot : {&mLayoutFrameSlot, &mLayoutTitleSlot, &mLayoutToolbarSlot, &mLayoutAddSlot, &mLayoutLayersSlot,
                       &mLayoutPanelSlot, &mLayoutStatusSlot})
    {
        slot->reset();
    }

    el::set_cursor(el::cursor_type::arrow);
    mEffectSignature.clear();
    Mark(kPage);
}

void Shell::SyncLayoutEditor()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    // A node of that name in another preset is not the one this was opened from.
    if (mState.activePresetId != st->presetId)
    {
        st->nodeId = kLayoutStandInId;
    }

    const auto& layouts = mState.layouts;
    const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(st->nodeId) : nullptr;

    // The library or its pictures changed: draw them again.
    if (layouts.revision != st->layoutsRevision)
    {
        st->layoutsRevision = layouts.revision;
        mLayoutImages->Clear();
        st->canvasDirty = st->panelDirty = st->layersDirty = true;
    }

    // Node bypass changed (e.g. clicking a bypass overlay in Preview mode): redraw conditional overlays.
    const bool nodeEnabled = node != nullptr ? node->enabled : true;

    if (nodeEnabled != st->lastNodeEnabled)
    {
        st->lastNodeEnabled = nodeEnabled;
        st->canvasDirty = true;
    }

    // In the active chain, preview plays it; elsewhere there is nothing to play.
    if ((node != nullptr) != st->inChain)
    {
        st->inChain = node != nullptr;
        st->canvasDirty = st->chromeDirty = true;
    }

    TakeLayoutImagePick();
    TakeLayoutExport();
    TakeLayoutImport();
    TakeLayoutSave();

    // Once the saved layout is in the library, it is what the effect shows: a rule choosing
    // another (the standard controls, an older layout) would hide what was just made.
    if (!st->savedLayoutId.empty() && node != nullptr && layouts.rawLayouts.count(st->savedLayoutId) != 0)
    {
        const auto* shown = ResolveLayoutForNode(mState, *node);

        if (shown == nullptr || shown->layoutId != st->savedLayoutId)
        {
            mSession.Commands().SetSetting(
                kLayoutPreferencesSetting,
                RulesWithLayoutChoice(mState.appSettings, mState, *node, st->savedLayoutId, LayoutNowIso()));
        }

        st->savedLayoutId.clear();
    }

    if (st->closeOnceSaved && st->saveSerial < 0 && (st->savedLayoutId.empty() || node == nullptr))
    {
        CloseLayoutEditor(false);
        return;
    }

    // The preview is the effect's own: a model or IR chosen in it, its tabs, what comes and goes.
    if (st->preview && st->inChain)
    {
        if (auto plays = EffectPageSignature(); plays != st->playsFor)
        {
            st->playsFor = std::move(plays);
            st->canvasDirty = true;
        }
    }

    SyncLayoutEditorFrame();
    const bool changed = st->canvasDirty || st->panelDirty || st->layersDirty || st->chromeDirty;

    if (std::exchange(st->canvasDirty, false))
    {
        RebuildLayoutEditorCanvas();
    }

    if (std::exchange(st->panelDirty, false))
    {
        Fill(*mLayoutPanelSlot, BuildLayoutEditorPanel());
        Fill(*mLayoutAddSlot, BuildLayoutAddList(st->width == LayoutEditorWidth::Small ? st->panelWidth : 220.0f));
    }

    if (std::exchange(st->layersDirty, false))
    {
        float height = 0.0f;
        auto layers = BuildLayoutLayersList(height);
        // Over the properties the layers take what they need, and no more than leaves those room.
        Fill(*mLayoutLayersSlot,
             st->width == LayoutEditorWidth::Small
                 ? layers
                 : FixedHeight(std::min(height, std::round(PageArea(true).height() * 0.34f)), layers));
    }

    if (std::exchange(st->chromeDirty, false))
    {
        Fill(*mLayoutTitleSlot, BuildLayoutEditorTitle());
        Fill(*mLayoutToolbarSlot, BuildLayoutEditorToolbar());
        Fill(*mLayoutStatusSlot, BuildLayoutEditorStatus());
    }

    // The name as an undo or an import left it, unless it is being typed.
    if (const auto name = st->nameBox.lock(); name && !st->typing.keep)
    {
        const auto shown = st->draft.value("name", std::string());

        if (name->get_utf8() != shown)
        {
            name->set_text(shown);
        }
    }

    if (changed)
    {
        // The layers and the tools take what room they now need.
        mSession.View().layout();
        mSession.View().refresh();
    }
}

/// A picture chosen with the host's file dialog goes to the picker that asked for it; one with no
/// picker, where its purpose says.
void Shell::TakeLayoutImagePick()
{
    const auto st = mLayoutEditor;

    if (mState.layouts.lastImagePick.serial == st->imageSerial)
    {
        return;
    }

    st->imageSerial = mState.layouts.lastImagePick.serial;
    const auto pick = mState.layouts.lastImagePick;

    if (st->onImagePicked && (st->pendingPickerId.empty() || pick.pickerId == st->pendingPickerId))
    {
        auto cb = std::move(st->onImagePicked);
        st->onImagePicked = nullptr;
        st->pendingPickerId.clear();
        cb(pick.imageId);
    }
    else if (pick.purpose == "background")
    {
        EditLayoutDraft(
            "background-image",
            [&](nlohmann::json& d) {
                return !layout_edit::SetImageBackground(d, pick.layerIndex, pick.imageId).Empty();
            },
            true);
        SelectLayoutElement(Ref::Background(pick.layerIndex));
    }
    else if (pick.purpose == "overlay")
    {
        EditLayoutDraft(
            "overlay-image",
            [&](nlohmann::json& d) {
                auto* overlay = layout_edit::Find(d, Ref::Overlay(pick.paramKey));

                if (overlay == nullptr)
                {
                    return false;
                }

                auto& style = (*overlay)["style"];

                if (!style.is_object())
                {
                    style = nlohmann::json::object();
                }

                if (!style.contains("imageId") || !style["imageId"].is_string() ||
                    style["imageId"].get<std::string>().empty())
                {
                    style["backgroundOpacity"] = 0.0;
                    style["borderWidth"] = 0.0;
                }

                style["imageId"] = pick.imageId;
                return true;
            },
            true);
    }
}

void Shell::TakeLayoutExport()
{
    const auto st = mLayoutEditor;

    if (mState.layouts.lastExport.serial == st->exportSerial)
    {
        return;
    }

    st->exportSerial = mState.layouts.lastExport.serial;
    const auto& exp = mState.layouts.lastExport;

    if (exp.ok)
    {
        ShowToast(Tr("layouts.layoutExported"), exp.path, false);
    }
    else if (!exp.canceled)
    {
        ShowToast(Tr("common.exportFailed"), exp.message.empty() ? Tr("layouts.couldNotExportLayout") : exp.message,
                  true);
    }
}

void Shell::TakeLayoutImport()
{
    const auto st = mLayoutEditor;

    if (mState.layouts.lastImport.serial == st->importSerial)
    {
        return;
    }

    st->importSerial = mState.layouts.lastImport.serial;
    const auto& imp = mState.layouts.lastImport;

    if (!imp.ok || !imp.layout.is_object())
    {
        if (!imp.canceled)
        {
            ShowToast(Tr("common.importFailed"),
                      imp.message.empty() ? Tr("layouts.couldNotImportLayoutArchive") : imp.message, true);
        }

        return;
    }

    std::vector<std::string> params, slots;

    if (const auto* type = mState.FindEffectType(st->effectType))
    {
        for (const auto& param : type->parameters)
        {
            params.push_back(param.key);
        }
    }

    for (const auto& slot : LayoutEditorSlots())
    {
        slots.push_back(slot.controlKey);
    }

    const auto prepared = layout_edit::PrepareImportedLayout(
        imp.layout, st->effectType, st->blendId, st->draft.value("layoutId", layout_edit::NewId("layout")),
        st->draft.value("name", st->effectName), params, slots, LayoutNowIso());
    EditLayoutDraft(
        {},
        [&](nlohmann::json& d) {
            d = prepared.layout;
            return true;
        },
        true);
    SelectLayoutElement({});

    // What was left out of it, in the one line.
    std::string notes;
    const auto note = [&notes](const char* key, int count) {
        if (count > 0)
        {
            notes += (notes.empty() ? "" : ", ") + std::string(Tr(key, {{"count", count}}));
        }
    };
    note("layouts.imagesCouldNotBeUsed", imp.skippedImages);
    note("layouts.controlsDontMatchThisEffect", prepared.unmatchedControls);
    ShowToast(Tr("common.layoutImported"), notes, false);
}

void Shell::TakeLayoutSave()
{
    const auto st = mLayoutEditor;

    if (st->saveSerial < 0)
    {
        return;
    }

    const auto& reply = mState.layouts.lastSave;
    const bool answered = reply.serial > st->saveSerial;

    if (!answered && UiSession::Now() <= st->saveDeadline)
    {
        return;
    }

    st->saveSerial = -1;
    st->chromeDirty = true;
    const auto sent = std::exchange(st->savingDump, {});

    if (!answered || !reply.ok)
    {
        // Written in the designer until the next save, rather than said and gone.
        st->closeOnceSaved = false;
        st->saveError =
            !answered
                ? std::string(Tr("layouts.theLayoutMayNotHave"))
                : std::string(Tr("layouts.layoutNotSaved",
                                 {{"message", reply.message.empty() ? std::string(Tr("layouts.theEngineCouldNotWrite"))
                                                                    : reply.message}}));
        return;
    }

    st->savedDump = !sent.empty() ? sent : st->draft.dump();
    st->inLibrary = true;
    st->fromFactory = false;
    st->savedLayoutId = st->fromEffect ? reply.layoutId : std::string();
    ShowToast(Tr("common.layoutSaved"), st->draft.value("name", std::string()), false);
}

std::string Shell::LayoutStandardFor() const
{
    const auto& st = *mLayoutEditor;
    const bool plays = st.preview && st.inChain;
    return StandardControlsKey(st.draft) + "|" + std::to_string(st.layoutsRevision) + "|" +
           (plays ? EffectPageSignature() : std::string());
}

const LayoutStandardControls& Shell::LayoutEditorStandardControls(const EffectLayout& layout)
{
    const auto st = mLayoutEditor;
    const auto wanted = LayoutStandardFor();

    if (st->standardFor == wanted)
    {
        return st->standard;
    }

    st->standardFor = wanted;
    const auto* live = mState.activePreset ? mState.activePreset->graph.FindNode(st->nodeId) : nullptr;
    float height = 0.0f;

    if (st->preview && live != nullptr)
    {
        // The effect itself: its curve, its tab and its band are the page's, which is under this.
        LayoutStandardRequest request{*live, layout, {}};
        BuildEffectPage(1.0f, height, &request);
        st->standard = std::move(request.made);
        return st->standard;
    }

    // At its default values, so what the page shows of the effect itself is put back after.
    auto plot = std::exchange(mEffectPlot, std::nullopt);
    auto bands = std::exchange(mMultibandPlot, nullptr);
    auto bandSource = mMultibandSource;
    auto status = std::exchange(mEffectDspStatus, nullptr);
    const auto advancedFor = mShowAdvancedFor;
    const auto eqBandFor = mEqBandFor;
    const bool advanced = mShowAdvanced, eqBandTapped = mEqBandTapped;
    const int eqBand = mEqBand;

    LayoutStandardRequest request{st->standIn, layout, {}};
    BuildEffectPage(1.0f, height, &request);
    st->standard = std::move(request.made);

    if (mEffectPlot)
    {
        SyncEqPlot(*mEffectPlot); // its curve, drawn once: nothing moves it here
    }

    mEffectPlot = std::move(plot);
    mMultibandPlot = std::move(bands);
    mMultibandSource = std::move(bandSource);
    mEffectDspStatus = std::move(status);
    mShowAdvancedFor = advancedFor;
    mShowAdvanced = advanced;
    mEqBandFor = eqBandFor;
    mEqBandTapped = eqBandTapped;
    mEqBand = eqBand;
    return st->standard;
}

LayoutViewInput Shell::LayoutEditorView(const EffectLayout& layout, double scale)
{
    const auto st = mLayoutEditor;
    const auto* live = mState.activePreset ? mState.activePreset->graph.FindNode(st->nodeId) : nullptr;

    // The effect with nothing set: what it holds is kept, so a slot reads as it does on the page.
    st->standIn = live != nullptr ? *live : guitarfx::GraphNode{};
    st->standIn.id = kLayoutStandInId;
    st->standIn.type = st->effectType;
    st->standIn.params.clear();

    LayoutViewInput input;
    input.layout = &layout;
    input.node = st->preview && live != nullptr ? live : &st->standIn;
    input.type = mState.FindEffectType(st->effectType);
    input.scale = scale;
    input.resourceSlot = LayoutSlotRows(*input.node);

    if (layout.useDefaultControls)
    {
        const auto& standard = LayoutEditorStandardControls(layout);
        input.defaultControls = standard.element;
        input.defaultControlsSize = standard.size;
        input.defaultControlsFit = standard.fit;
    }

    return input;
}

std::optional<LayoutSize> Shell::DrawnLayoutSize(const Ref& ref) const
{
    const auto* item = mLayoutEditor ? mLayoutEditor->FindItem(ref) : nullptr;
    return item != nullptr ? std::optional<LayoutSize>(LayoutSize{item->box.width, item->box.height}) : std::nullopt;
}

void Shell::RebuildLayoutEditorCanvas()
{
    const auto st = mLayoutEditor;

    if (!st || !mLayoutCanvas)
    {
        return;
    }

    const auto* type = mState.FindEffectType(st->effectType);
    st->parsed = ParseEffectLayout(st->draft);
    const auto input = LayoutEditorView(st->parsed, st->zoom);
    auto parts = BuildLayoutView(mTheme, *mLayoutImages, input, LayoutActionsFor(input.node->id));
    mLayoutCanvas->SetSubject(parts.element, parts.size);

    // Preview plays the effect, so its knobs follow it as the page's do.
    if (st->preview && st->inChain)
    {
        for (const auto& control : parts.controls)
        {
            mLive.Feed(control, [this, nodeId = st->nodeId](LayoutControlView& c) {
                const auto* n = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;
                return n != nullptr && c.Update(*n);
            });
        }
    }

    // Where each element is, for the canvas's picking, outlines and guides; bottom first.
    std::vector<LayoutEditorItem> items;
    const auto& d = st->draft;

    for (const auto& overlay : st->parsed.overlays)
    {
        LayoutEditorItem item;
        item.ref = Ref::Overlay(overlay.id);
        item.box = {overlay.position.x, overlay.position.y, overlay.size.width, overlay.size.height};
        item.resize = LayoutEditorItem::Resize::Corner;
        item.powerBadge = overlay.toggleBypassOnClick;
        item.hiddenOverlay = !LayoutOverlayVisible(overlay, !st->lastNodeEnabled);
        items.push_back(item);
    }

    if (st->parsed.useDefaultControls)
    {
        // As they are drawn, or the box they stay in when the layout gives them one.
        LayoutEditorItem item;
        item.ref = Ref::Controls();
        const auto& at = st->parsed.defaultControlsOffset;
        const auto& scale = st->parsed.defaultControlsScale;
        const auto& made = st->standard;
        const auto area = layout_edit::SizeOf(d, item.ref);
        item.box = {std::round(at.x), std::round(at.y),
                    area ? area->width : std::max(24.0, made.size.x * scale.x * made.fit),
                    area ? area->height : std::max(24.0, made.size.y * scale.y * made.fit)};
        item.resize = LayoutEditorItem::Resize::Corner;
        items.push_back(item);
    }
    else
    {
        for (const auto& control : st->parsed.controls)
        {
            LayoutEditorItem item;
            item.ref = Ref::Control(control.paramKey);
            const bool slot = IsLayoutResourceControl(control);

            if (const auto placed = parts.placed.find(control.paramKey); placed != parts.placed.end())
            {
                const auto& r = placed->second;
                item.box = {r.left, r.top, r.width(), r.height()};
            }
            else
            {
                // A parameter the effect has no more, or a slot it does not offer: still there to
                // move or delete.
                const auto name = layout_edit::NameOf(d, item.ref, type);
                item.box = {control.position.x, control.position.y, slot ? 180.0 : 72.0, slot ? 26.0 : 64.0};
                item.placeholder = true;
                item.caption = name.name;
            }

            if (slot)
            {
                item.resize = LayoutEditorItem::Resize::Width;
            }

            items.push_back(item);
        }
    }

    for (const auto& label : st->parsed.textLabels)
    {
        LayoutEditorItem item;
        item.ref = Ref::Label(label.id);
        std::string text = label.text;
        std::replace(text.begin(), text.end(), '\n', ' ');
        const float size = std::clamp(static_cast<float>(label.fontSize), 1.0f, 512.0f);
        const float width =
            text.empty() ? 40.0f : MeasureTextWidth(text, LayoutFont(label.fontFamily, label.fontWeight).size(size));
        item.box = {std::round(label.position.x), std::round(label.position.y), std::max(8.0f, width),
                    std::ceil(size * 1.25f)};
        items.push_back(item);
    }

    st->items = std::move(items);

    // A selection whose element went (an undo, a delete) is the canvas again.
    if (!st->selected.Empty() && layout_edit::Find(st->draft, st->selected) == nullptr)
    {
        st->selected = {};
        st->panelDirty = st->layersDirty = st->chromeDirty = true;
    }

    mSession.View().refresh();
}

void Shell::EditLayoutDraft(const std::string& key, const std::function<bool(nlohmann::json&)>& edit, bool structural)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    // An edit of its own comes after what is typed in a field and not yet entered.
    if (key.empty())
    {
        CommitLayoutField();
    }

    auto before = st->draft;

    if (!edit(st->draft))
    {
        return;
    }

    st->history.Record(before, key, UiSession::Now());

    if (key.empty())
    {
        st->history.Break();
    }

    st->canvasDirty = st->chromeDirty = st->layersDirty = true;
    st->panelDirty = st->panelDirty || structural;
}

void Shell::SelectLayoutElement(const Ref& ref)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    CommitLayoutField();

    // In a small window what is picked shows its properties.
    if (!ref.Empty())
    {
        st->tab = LayoutEditorState::Tab::Properties;
    }

    if (st->selected == ref)
    {
        return;
    }

    st->selected = ref;
    st->revealLayer = true;
    st->panelScroll.reset();
    st->history.Break();
    st->panelDirty = st->layersDirty = st->chromeDirty = true;
    mSession.View().refresh();
}

void Shell::StepLayoutHistory(bool redo)
{
    const auto st = mLayoutEditor;

    // In the middle of a drag, what there is to take back is the drag.
    if (!st || st->preview || (mLayoutCanvas && mLayoutCanvas->CancelGesture()))
    {
        return;
    }

    CommitLayoutField();

    if (redo ? st->history.Redo(st->draft) : st->history.Undo(st->draft))
    {
        layout_edit::Normalize(st->draft);
        st->canvasDirty = st->panelDirty = st->layersDirty = st->chromeDirty = true;
    }
}

void Shell::SetLayoutEditorZoom(double zoom, bool fitted)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    zoom = std::clamp(zoom, 0.25, 3.0);
    st->fitted = fitted;

    if (std::abs(zoom - st->zoom) > 1e-6)
    {
        st->zoom = zoom;
        st->canvasDirty = st->chromeDirty = true;
    }
}
} // namespace nanoq::ui
