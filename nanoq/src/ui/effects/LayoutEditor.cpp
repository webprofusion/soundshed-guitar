// The layout designer (LayoutEditor.h), the shell's side: opening it on a layout, a copy or a new
// one; closing it; following the engine's answers; drawing the draft; editing it, with undo; and
// the zoom, as the web UI's layoutDesigner.ts does. The commands, the toolbar and the status line
// are LayoutEditorActions.cpp's.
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

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using layout_edit::Kind;
using layout_edit::Ref;

namespace
{
constexpr float kToolbarHeight = 46.0f;
constexpr float kStatusHeight = 26.0f;
constexpr float kPanelWidth = 300.0f;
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

const guitarfx::GraphNode& LayoutStandIn(const std::string& effectType)
{
    static guitarfx::GraphNode node;
    node.type = effectType;
    node.id = "__layout-editor__";
    return node;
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
    st->nodeId = node != nullptr ? node->id : "__layout-editor__";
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

    CloseOverlay();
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
            st->panelDirty = st->chromeDirty = st->canvasDirty = true;
        }
    };
    hooks.menu = [this](const Ref& ref, el::point at) { OpenLayoutElementMenu(ref, at); };
    hooks.key = [this](const el::key_info& k) { return LayoutEditorKey(k); };
    hooks.zoom = [this](double zoom, bool fitted) { SetLayoutEditorZoom(zoom, fitted); };
    mLayoutCanvas = std::make_shared<LayoutEditorCanvas>(mTheme, st, hooks);

    mLayoutToolbarSlot = MakeSlot();
    mLayoutPanelSlot = MakeSlot();
    mLayoutStatusSlot = MakeSlot();
    const auto rule = [this](bool vertical) {
        auto line = Fill(mTheme.ModalRule(), std::make_shared<el::element>());
        return vertical ? FixedWidth(1, line) : FixedHeight(1, line);
    };
    const float panelWidth = std::min(kPanelWidth, std::max(220.0f, ViewSize().x * 0.34f));
    st->panelWidth = panelWidth;
    auto body = Row({Stretch(mLayoutCanvas), rule(true), FixedWidth(panelWidth, mLayoutPanelSlot)});
    auto frame = Col({FixedHeight(kToolbarHeight, mLayoutToolbarSlot), rule(false), body, rule(false),
                      FixedHeight(kStatusHeight, mLayoutStatusSlot)});

    // The face takes every click, so nothing under the designer hears one.
    mLayoutEditorLayer = KeyLayer(Over(frame, el::share(Surface(mTheme.ModalBg(), mTheme.ModalBg(), 0.0f))));
    mSession.View().add(mLayoutEditorLayer);
    SyncLayoutEditor();

    // The canvas takes the keys from the start, so the arrows nudge and Delete deletes.
    mSession.View().post([this, weak = std::weak_ptr<LayoutEditorCanvas>(mLayoutCanvas)] {
        if (const auto canvas = weak.lock())
        {
            FocusInView(mSession.View(), *canvas);
        }
    });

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
    mLayoutToolbarSlot.reset();
    mLayoutPanelSlot.reset();
    mLayoutStatusSlot.reset();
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

    const auto& layouts = mState.layouts;
    const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(st->nodeId) : nullptr;

    // The library or its pictures changed: draw them again.
    if (layouts.revision != st->layoutsRevision)
    {
        st->layoutsRevision = layouts.revision;
        mLayoutImages->Clear();
        st->canvasDirty = st->panelDirty = true;
    }

    // Node bypass changed (e.g. clicking a bypass overlay in Preview mode): redraw conditional overlays.
    const bool nodeEnabled = node != nullptr ? node->enabled : true;

    if (nodeEnabled != st->lastNodeEnabled)
    {
        st->lastNodeEnabled = nodeEnabled;
        st->canvasDirty = true;
    }

    // A picture chosen with the host's file dialog: route to the active picker callback first,
    // else fall back to legacy background/overlay purpose routing.
    if (layouts.lastImagePick.serial != st->imageSerial)
    {
        st->imageSerial = layouts.lastImagePick.serial;
        const auto pick = layouts.lastImagePick;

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

    // The engine's answer to an export.
    if (layouts.lastExport.serial != st->exportSerial)
    {
        st->exportSerial = layouts.lastExport.serial;
        const auto& exp = layouts.lastExport;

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

    // The engine's answer to an import.
    if (layouts.lastImport.serial != st->importSerial)
    {
        st->importSerial = layouts.lastImport.serial;
        const auto& imp = layouts.lastImport;

        if (imp.ok && imp.layout.is_object())
        {
            const auto* type = mState.FindEffectType(st->effectType);
            std::vector<std::string> validParams;

            if (type != nullptr)
            {
                for (const auto& p : type->parameters)
                {
                    validParams.push_back(p.key);
                }
            }

            std::vector<std::string> validResources;

            for (const auto& r : layout_edit::ResourceCandidates(type, {}))
            {
                validResources.push_back(r.controlKey);
            }

            const auto prepared = layout_edit::PrepareImportedLayout(
                imp.layout, st->effectType, st->blendId, st->draft.value("layoutId", layout_edit::NewId("layout")),
                st->draft.value("name", st->effectName), validParams, validResources, LayoutNowIso());

            EditLayoutDraft(
                {},
                [&](nlohmann::json& d) {
                    d = prepared.layout;
                    return true;
                },
                true);
            SelectLayoutElement({});

            std::string detail;

            if (imp.importedImages > 0)
            {
                detail = std::to_string(imp.importedImages) + (imp.importedImages == 1 ? " image" : " images");
            }

            if (imp.skippedImages > 0)
            {
                if (!detail.empty())
                {
                    detail += " \xC2\xB7 ";
                }

                detail += Tr("layouts.skipped", {{"count", imp.skippedImages}});
            }

            if (prepared.unmatchedControls > 0)
            {
                if (!detail.empty())
                {
                    detail += " \xC2\xB7 ";
                }

                detail += Tr("layouts.unmatchedControls", {{"count", prepared.unmatchedControls}});
            }

            ShowToast(Tr("common.layoutImported"), detail, false);
        }
        else if (!imp.canceled)
        {
            ShowToast(Tr("common.importFailed"),
                      imp.message.empty() ? Tr("layouts.couldNotImportLayoutArchive") : imp.message, true);
        }
    }

    // The engine's answer to a save.
    if (st->saveSerial >= 0)
    {
        const auto& reply = layouts.lastSave;

        if (reply.serial > st->saveSerial)
        {
            st->saveSerial = -1;
            st->chromeDirty = true;

            if (reply.ok)
            {
                st->savedDump = !st->savingDump.empty() ? std::exchange(st->savingDump, {}) : st->draft.dump();
                st->inLibrary = true;
                st->fromFactory = false;
                st->savedLayoutId = reply.layoutId;
                ShowToast(Tr("common.layoutSaved"), st->draft.value("name", std::string()), false);
            }
            else
            {
                st->savingDump.clear();
                st->closeOnceSaved = false;
                ShowToast(Tr("layouts.layoutNotSaved2"),
                          reply.message.empty() ? Tr("layouts.theEngineCouldNotWrite") : reply.message, true);
            }
        }
        else if (UiSession::Now() > st->saveDeadline)
        {
            st->saveSerial = -1;
            st->savingDump.clear();
            st->closeOnceSaved = false;
            st->chromeDirty = true;
            ShowToast(Tr("layouts.layoutNotSaved2"), Tr("common.theEngineDidNotAnswer"), true);
        }
    }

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

    bool changed = false;

    if (st->canvasDirty)
    {
        st->canvasDirty = false;
        RebuildLayoutEditorCanvas();
        changed = true;
    }

    if (st->panelDirty && mLayoutPanelSlot)
    {
        st->panelDirty = false;
        Fill(*mLayoutPanelSlot, BuildLayoutEditorPanel());
        changed = true;
    }

    if (st->chromeDirty && mLayoutToolbarSlot)
    {
        st->chromeDirty = false;
        Fill(*mLayoutToolbarSlot, BuildLayoutEditorToolbar());
        Fill(*mLayoutStatusSlot, BuildLayoutEditorStatus());
        changed = true;
    }

    if (changed)
    {
        mSession.View().refresh();
    }
}

void Shell::RebuildLayoutEditorCanvas()
{
    const auto st = mLayoutEditor;

    if (!st || !mLayoutCanvas)
    {
        return;
    }

    const auto* found = mState.activePreset ? mState.activePreset->graph.FindNode(st->nodeId) : nullptr;
    const auto& node = found != nullptr ? *found : LayoutStandIn(st->effectType);
    const auto* type = mState.FindEffectType(st->effectType);
    st->parsed = ParseEffectLayout(st->draft);

    LayoutViewInput input;
    input.layout = &st->parsed;
    input.node = &node;
    input.type = type;
    input.scale = st->zoom;

    if (found != nullptr)
    {
        input.resourceSlot = LayoutSlotRows(node);
    }

    auto parts = BuildLayoutView(mTheme, *mLayoutImages, input, LayoutActionsFor(st->nodeId));
    mLayoutCanvas->SetSubject(parts.element, parts.size);

    // Preview plays the effect, so its knobs follow it as the page's do.
    for (const auto& control : parts.controls)
    {
        mLive.Feed(control, [this, nodeId = st->nodeId](LayoutControlView& c) {
            const auto* n = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;
            return n != nullptr && c.Update(*n);
        });
    }

    // Where each element is, for the canvas's picking, outlines and guides; bottom first.
    std::vector<LayoutEditorItem> items;
    const auto& d = st->draft;
    const double w = st->parsed.dimensions.width, h = st->parsed.dimensions.height;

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
        // Drawn by the effect page, not here: a block where they go, their area when they have one.
        LayoutEditorItem item;
        item.ref = Ref::Controls();
        const auto& at = st->parsed.defaultControlsOffset;
        const auto area = layout_edit::SizeOf(d, item.ref);
        item.box = {at.x, at.y, area ? area->width : std::max(40.0, w - at.x - 8.0),
                    area ? area->height : std::clamp(h - at.y - 8.0, 40.0, 160.0)};
        item.resize = LayoutEditorItem::Resize::Corner;
        item.placeholder = true;
        item.caption = area ? Tr("layouts.standardControlsTheirArea") : Tr("common.standardControls");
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
                item.caption = name.name + (slot ? " (no such slot)" : " (not on this effect)");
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
        st->panelDirty = true;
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

    st->canvasDirty = st->chromeDirty = true;
    st->panelDirty = st->panelDirty || structural;
}

void Shell::SelectLayoutElement(const Ref& ref)
{
    const auto st = mLayoutEditor;

    if (!st || st->selected == ref)
    {
        return;
    }

    st->selected = ref;
    st->history.Break();
    st->panelDirty = st->chromeDirty = true;
    mSession.View().refresh();
}

void Shell::StepLayoutHistory(bool redo)
{
    const auto st = mLayoutEditor;

    if (st && (redo ? st->history.Redo(st->draft) : st->history.Undo(st->draft)))
    {
        layout_edit::Normalize(st->draft);
        st->canvasDirty = st->panelDirty = st->chromeDirty = true;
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

    if (std::abs(zoom - st->zoom) > 1e-6 || fitted)
    {
        st->zoom = zoom;
        st->canvasDirty = st->chromeDirty = true;
    }
}
} // namespace nanoq::ui
