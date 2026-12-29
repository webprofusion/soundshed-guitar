// The effect page's custom layouts: the layout an effect resolves to (the web UI's
// resolveLayoutForNode), drawn in the controls section and bound to the node (LayoutView.cpp).
// Which layout is the shared client's decision (core/src/uiclient/EffectLayouts.h); choosing one
// is LayoutPicker.cpp.

#include "ui/shell/Shell.h"

#include "dsp/EffectGuids.h"
#include "ui/UiText.h"
#include "uiclient/ExposedResources.h"
#include "uiclient/ParamFormat.h"

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

LayoutActions Shell::LayoutActionsFor(const std::string& nodeId)
{
    LayoutActions actions;
    actions.setParam = [this, nodeId](const EffectParamInfo& param, double value) {
        mSession.Commands().SetNodeParam(nodeId, param.key, value);
        NoteChainEdit();
        Mark(kValues);
    };
    actions.editValue = [this, nodeId](const EffectParamInfo& param) {
        const auto* n = SelectedNode();

        if (n == nullptr || n->id != nodeId)
        {
            return;
        }

        OpenPrompt(param.name, EditableParamText(param, NodeParamValue(*n, param)), Tr("common.set"),
                   {.placeholder = Tr("layouts.value")}, [this, nodeId, param](const std::string& entered) {
                       if (const auto typed = ParseTypedNumber(entered))
                       {
                           mSession.Commands().SetNodeParam(nodeId, param.key, SnapParamValue(param, *typed));
                           NoteChainEdit();
                           Mark(kValues);
                       }
                   });
    };
    actions.menu = [this](const EffectParamInfo& param, el::point at) {
        if (const auto* n = SelectedNode())
        {
            OpenNodeParamMidiMenu(*n, param.key, at);
        }
    };
    // Read the node at the time of the click: the layout outlives the value it was built with.
    actions.toggleBypass = [this, nodeId] {
        const auto* n = SelectedNode();

        if (n != nullptr && n->id == nodeId)
        {
            mSession.Commands().SetNodeBypassed(nodeId, n->enabled);
        }
    };
    return actions;
}

std::function<LayoutSlotRow(const LayoutResourceSlot&)> Shell::LayoutSlotRows(const guitarfx::GraphNode& node)
{
    // A model or IR slot the layout places is the editor's own slot row, put where the layout
    // says: the effect's slots by index ("__resource__:primary:<index>"), two for the IR Cabinet,
    // or a composite's or Custom Effect's by the slot's id ("__resource__:<id>:<index>").
    return [this, &node](const LayoutResourceSlot& slot) -> LayoutSlotRow {
        LayoutSlotRow made;
        const auto* type = mState.FindEffectType(node.type);

        for (const auto& exposed : NodeExposedResources(mState, node))
        {
            if (exposed.resourceId == slot.resourceType && exposed.resourceType != "plugin")
            {
                made.name = exposed.displayName.empty() ? exposed.resourceId : exposed.displayName;
                made.row = BuildResourceSlot(node, exposed.resourceType, exposed.resourceIndex, made.name, false, false,
                                             exposed.allowBrowseFile, &made.width);
                return made;
            }
        }

        if (type == nullptr || type->resourceType.empty() || type->resourceType == "plugin")
        {
            return made;
        }

        if (slot.resourceType != "primary" && slot.resourceType != type->resourceType)
        {
            return made;
        }

        const bool cab = node.type == guitarfx::EffectGuids::kCabIr;

        if (slot.resourceIndex >= (cab ? 2 : 1))
        {
            return made;
        }

        const auto& rt = type->resourceType;
        made.name = rt == "nam" ? Tr("common.model")
                    : rt == "ir"
                        ? (cab ? (slot.resourceIndex == 0 ? Tr("common.irA") : Tr("common.irB")) : Tr("common.ir"))
                        : Tr("common.resource");
        made.row = BuildResourceSlot(node, rt, cab ? slot.resourceIndex : -1, made.name, cab && slot.resourceIndex == 1,
                                     false, true, &made.width);
        return made;
    };
}

Ptr Shell::BuildEffectLayout(const guitarfx::GraphNode& node, const EffectLayout& layout, float width,
                             float availableHeight, Ptr defaultControls, el::extent controlsSize, float& height,
                             float zoom, float controlsFit)
{
    // The pictures' list is asked for the first time a layout draws, as the web UI asks; the
    // pictures themselves are read from their files as they are drawn.
    mSession.Client().RequestLayoutImages();

    const auto fit =
        ComputeLayoutScale(layout.dimensions.width, layout.dimensions.height, width, availableHeight, layout.scaling);
    const std::string nodeId = node.id;
    const auto actions = LayoutActionsFor(nodeId);

    LayoutViewInput input;
    input.layout = &layout;
    input.node = &node;
    input.type = mState.FindEffectType(node.type);
    input.scale = fit.scale;
    input.drawnScale = fit.scale * zoom;
    input.defaultControls = std::move(defaultControls);
    input.defaultControlsSize = controlsSize;
    input.defaultControlsFit = controlsFit;
    // A model or IR slot the layout places is the editor's own slot row, put where the layout
    // says (LayoutSlotRows).
    input.resourceSlot = LayoutSlotRows(node);

    auto parts = BuildLayoutView(mTheme, *mLayoutImages, input, actions);

    for (const auto& control : parts.controls)
    {
        mLive.Feed(control, [this, nodeId](LayoutControlView& c) {
            const auto* n = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;
            return n != nullptr && c.Update(*n);
        });
    }

    height = parts.size.y;

    if (!parts.element)
    {
        return std::make_shared<el::element>();
    }

    Ptr drawn = FixedWidth(parts.size.x, FixedHeight(parts.size.y, parts.element));

    // Too wide at its smallest scale it scrolls; narrower than the section it sits in the middle,
    // unless it asks to start at the left (layoutOverlay.ts applyCustomLayoutScaling).
    if (fit.overflows)
    {
        return HScroll(drawn);
    }

    if (fit.centred)
    {
        return Row({Stretch(), drawn, Stretch()});
    }

    return Row({drawn, Stretch()});
}
} // namespace nanoq::ui
