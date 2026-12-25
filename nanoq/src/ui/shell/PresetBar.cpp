/**
 * PresetBar.cpp - The preset's controls, the same six in every layout: previous, the heart and the
 * name, next, Save and "...", which opens the menu with everything else (OpenPresetMenu, Menus.cpp).
 */

#include "ui/shell/Shell.h"

#include "ui/shell/FrameParts.h"

#include "ui/UiText.h"
#include "uiclient/Automation.h"
#include "uiclient/PresetBrowse.h"

namespace nanoq::ui
{
using namespace frame;

Shell::PresetBar Shell::BuildPresetBar(bool large)
{
    auto& commands = mSession.Commands();
    const std::string presetId = mState.activePresetId;
    const bool dirty = mState.activePresetDirty;
    const bool favourite = guitarfx::uiclient::IsPresetFavorite(mState, presetId);
    const auto* summary = mState.FindPresetSummary(presetId);
    PresetBar bar;

    const auto step = [this, large](const char* icon, int delta, const char* target) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, icon, IconButton::Look::Soft);
        b->Size(large ? 34.0f : 28.0f, large ? 34.0f : 28.0f).IconSize(large ? 22.0f : 16.0f);
        b->onClick = [this, delta] { StepPresetWithConfirm(delta); };
        b->onMenu = [this, target](el::point at) {
            if (const auto learn = guitarfx::uiclient::RegistryLearnTarget(mState.automation, target))
            {
                OpenMidiLearnMenu(*learn, at);
            }
        };
        return b;
    };
    bar.previous = step("ui-prev", -1, "preset.previous");
    bar.next = step("ui-next", 1, "preset.next");

    // The name opens the presets; the heart in it favourites the preset. The source badge (Factory,
    // User) says why Save makes a copy: under the name, or on a single line beside it where the
    // name keeps 180 px, which it works out from its own width as it draws, so the window's width
    // need not be in TopBarSignature (the source is).
    auto pill = std::make_shared<PresetPill>(mTheme, mIcons, PresetTitle(mState), favourite, dirty);
    pill->Badge(summary != nullptr ? SourceLabel(summary->source) : std::string(), 180.0f);

    if (large)
    {
        pill->TwoLines(46.0f);
    }

    pill->onClick = [this, p = pill.get()] { OpenPresetChooser(p->Bounds()); };
    pill->onFavourite = [&commands, presetId, favourite] {
        if (!presetId.empty())
        {
            commands.SetPresetFavorite(presetId, !favourite);
        }
    };
    bar.name = pill;

    // Dragged onto a folder of the chooser, the setlist or a pad (presets/drag.ts).
    if (!presetId.empty())
    {
        LibraryDrag drag;
        drag.id = presetId;
        drag.name = PresetTitle(mState);
        bar.name = LibraryDragSource(std::move(drag), pill);
    }

    // Save keeps the changes to any preset, a factory preset's as a copy (SaveActivePreset), and is
    // lit in the theme's unsaved colours while there are some.
    const auto saveButton = [&](bool labelled) {
        auto save = large ? std::make_shared<IconButton>(mTheme, mIcons, "ui-save", IconButton::Look::Tool)
                          : ToolButton(mTheme, mIcons, "ui-save", {});
        const bool canSave = guitarfx::uiclient::CanSaveActivePreset(mState);

        if (large)
        {
            save->Size(36, 34).IconSize(15);
        }

        if (labelled)
        {
            save->Label(TrUpper("common.save"), 12.0f).LabelPadding(24.0f);
        }

        save->Disabled(!canSave);
        save->AccessName(Tr("common.savePreset2"));
        save->Tooltip(SaveTooltip(mState));
        save->Unsaved(dirty && canSave);
        save->onClick = [this] { SaveActivePreset(false); };
        return save;
    };
    bar.save = saveButton(false);

    if (large)
    {
        bar.saveLabelled = saveButton(true);
    }

    auto more = large ? std::make_shared<IconButton>(mTheme, mIcons, "ui-more", IconButton::Look::Tool)
                      : ToolButton(mTheme, mIcons, "ui-more", {});

    if (large)
    {
        more->Size(36, 34).IconSize(17);
    }

    more->AccessName(Tr("presets.presetOptions"));
    more->Tooltip(Tr("presets.presetOptions"));
    more->onClick = [this, b = more.get()] { OpenPresetMenu(b->Bounds()); };
    bar.more = more;
    return bar;
}
} // namespace nanoq::ui
