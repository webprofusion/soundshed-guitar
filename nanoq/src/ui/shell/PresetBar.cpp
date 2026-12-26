/**
 * PresetBar.cpp - The preset's controls, the same seven in every layout: New, Save and "...", which
 * opens the menu with everything else (OpenPresetMenu, Menus.cpp), and previous, the heart and the
 * name, and next.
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
    // User) says why Save makes a copy: at the right, where the name keeps 180 px, which it works out
    // from its own width as it draws, so the window's width need not be in TopBarSignature (the
    // source is).
    auto pill = std::make_shared<PresetPill>(mTheme, mIcons, PresetTitle(mState), favourite, dirty);
    pill->Badge(summary != nullptr ? SourceLabel(summary->source) : std::string(), 180.0f);

    if (large)
    {
        pill->Large(36.0f);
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

    // The keys over the name in the full control bar, spelt out there, and beside it on one line.
    const auto key = [this, large](const char* icon) {
        return large ? std::make_shared<IconButton>(mTheme, mIcons, icon, IconButton::Look::Tool)
                     : ToolButton(mTheme, mIcons, icon, {});
    };

    // A small menu: an empty preset, or a basic chain.
    auto create = key("ui-new");
    create->AccessName(Tr("common.newPreset"));
    create->Tooltip(Tr("presets.chooseANewPresetConfiguration"));
    create->onClick = [this, b = create.get()] { OpenNewPresetMenu(b->Bounds()); };
    bar.create = create;

    // Save keeps the changes to any preset, a factory preset's as a copy (SaveActivePreset), and is
    // lit in the theme's unsaved colours while there are some.
    auto save = key("ui-save");
    const bool canSave = guitarfx::uiclient::CanSaveActivePreset(mState);
    save->Disabled(!canSave);
    save->AccessName(Tr("common.savePreset2"));
    save->Tooltip(SaveTooltip(mState));
    save->Unsaved(dirty && canSave);
    save->onClick = [this] { SaveActivePreset(false); };
    bar.save = save;

    auto more = key("ui-more");

    if (large)
    {
        create->Size(36, 30).IconSize(15).Label(TrUpper("common.new"), 12.0f).LabelPadding(24.0f);
        save->Size(36, 30).IconSize(15).Label(TrUpper("common.save"), 12.0f).LabelPadding(24.0f);
        more->Size(36, 30).IconSize(17);
    }

    more->AccessName(Tr("presets.presetOptions"));
    more->Tooltip(Tr("presets.presetOptions"));
    more->onClick = [this, b = more.get()] { OpenPresetMenu(b->Bounds()); };
    bar.more = more;
    return bar;
}
} // namespace nanoq::ui
