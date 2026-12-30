#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "ui/input/SystemPreferences.h"
#include "ui/library/ModelsIrsPage.h"
#include "uiclient/ChainLayout.h"

#include <algorithm>

// The keyboard shortcuts, as the web UI's (docs/user-interface.md, keyboard shortcuts): chain
// undo and redo; Space bypasses the effect whose card was clicked last, or taps the tempo;
// Delete removes that effect (a splitter or mixer goes back to one lane); F2 renames the scene;
// Esc closes the menu or dialog on top. None but Esc reach a text box being typed in (the
// router keeps those keys), and only Esc works while a dialog is open.

namespace nanoq::ui
{
bool Shell::RemoveChainNode(const std::string& nodeId)
{
    const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;

    if (node == nullptr)
    {
        return false;
    }

    auto& commands = mSession.Commands();

    // A split or its mix: the whole split collapses, as the web UI's cross on either does.
    if (guitarfx::uiclient::IsSplitterType(node->type) || guitarfx::uiclient::IsMixerType(node->type))
    {
        const auto layout = guitarfx::uiclient::BuildChainLayout(mState.activePreset->graph);

        if (const auto* item = layout.FindParallel(nodeId); item != nullptr && item->collapsible)
        {
            commands.CollapseSplit(item->splitNodeId);
            mSelectedNode.clear();
            mChainFocused = false;
            return true;
        }

        return false;
    }

    if (mSelectedNode == nodeId)
    {
        mSelectedNode.clear();
    }

    mChainFocused = false;
    commands.RemoveNode(nodeId);
    Mark(kChain | kPage);
    return true;
}

namespace
{
bool CommandHeld(int modifiers)
{
#if defined(__APPLE__)
    return (modifiers & (el::mod_command | el::mod_action)) != 0;
#else
    return (modifiers & (el::mod_control | el::mod_action)) != 0;
#endif
}
} // namespace

Ptr Shell::KeyLayer(Ptr layer, bool focusContent)
{
    auto router = std::make_shared<KeyRouter>(std::move(layer), focusContent);
    router->onKey = [this](const el::key_info& k) { return HandleKey(k); };
    router->ringColour = [this] { return FocusRingColour(mTheme.Accent(), mTheme.ModalBg()); };
    // The hover tooltip, over this layer while it is the top one (the page's router draws it
    // otherwise, under this layer).
    router->drawOver = [this, self = router.get()](const el::context& ctx) {
        if (self->Topmost(ctx.view))
        {
            Tooltips::Draw(ctx, mTheme);
        }
    };
    router->keyboard = mKeyboard;
    return router;
}

Ptr Shell::AvoidKeyboard(Ptr layer)
{
    return mKeyboard ? std::make_shared<BesideKeyboard>(std::move(layer), mKeyboard) : std::move(layer);
}

void Shell::TickKeyboard()
{
    if (!mKeyboard)
    {
        return;
    }

    auto& view = mSession.View();
    auto* router = KeyRouter::Focused(view);
    const auto field = router != nullptr ? router->TypingField(view) : std::nullopt;

    if (field)
    {
        mKeyboard->Update(view, router, field->field, field->layer, field->valueField);
    }
    else
    {
        mKeyboard->Update(view, nullptr, std::nullopt, {}, false);
    }
}

void Shell::TapTempo()
{
    if (!mTapTempo)
    {
        mTapTempo = std::make_shared<guitarfx::uiclient::TapTempo>();
    }

    if (const auto bpm = mTapTempo->Tap(UiSession::Now()))
    {
        mSession.Commands().SetMetronomeBpm(guitarfx::uiclient::ClampBpm(*bpm));
    }
}

bool Shell::HandleKey(const el::key_info& k)
{
    using el::key_code;

    if (k.action != el::key_action::press && k.action != el::key_action::repeat)
    {
        return false;
    }

    const bool repeat = k.action == el::key_action::repeat;

    // A key a slot maps, or any while a key learn waits, goes to the engine's mappings first.
    if (RouteAutomationKey(k))
    {
        return true;
    }

    if (k.key == key_code::escape)
    {
        // The file picker, unless an alert or a confirm came up over it (the engine's): that goes
        // first, as the top layer.
        const auto layerIndex = [&layers = mSession.View().content()](const Ptr& layer) {
            const auto found = std::find(layers.begin(), layers.end(), layer);
            return found != layers.end() ? static_cast<int>(found - layers.begin()) : -1;
        };

        if (mFilePicker && !(mOverlay && layerIndex(mOverlay) > layerIndex(mFilePickerLayer)))
        {
            CloseFilePicker({});
            return true;
        }

        if (mDropdown)
        {
            CloseDropdown();
            return true;
        }

        if (mThemeFlyout)
        {
            CloseThemeFlyout();
            return true;
        }

        if (mOverlay)
        {
            CancelOverlay();
            return true;
        }

        // The layout designer: out of preview, off the selection, then closed (asking first).
        if (mLayoutEditor)
        {
            return LayoutEditorKey(k);
        }

        // An audition puts back what was there.
        if (AuditionKey(k))
        {
            return true;
        }

        // A Tone 3000 tone page steps back, as the web UI's.
        if (mPage == Page::Tones && mTonesSection == TonesSection::Tone3000 && HasTone3000TonePage())
        {
            Tone3000TonePageBack();
            return true;
        }

        // Settings returns to the page it was opened from, as the web UI's (navigation.ts).
        if (mPage == Page::Settings)
        {
            CloseSettings();
            return true;
        }

        if (mPage == Page::Tuner)
        {
            CloseTuner();
            return true;
        }

        // An effect that has the stage gives it back to the chain.
        if (EffectOverChain())
        {
            ShowPage(Page::Chain);
            return true;
        }

        return false;
    }

    // Ctrl+= and Ctrl+- step the UI zoom through the zoom picker's stops, Ctrl+0 puts it back
    // to 100%, as a browser's zoom keys do: anywhere, as they are the window's.
    if (CommandHeld(k.modifiers) && !(k.modifiers & el::mod_alt))
    {
        if (k.key == key_code::equal || k.key == key_code::kp_add)
        {
            StepZoom(1);
            return true;
        }

        if (k.key == key_code::minus || k.key == key_code::kp_subtract)
        {
            StepZoom(-1);
            return true;
        }

        if ((k.key == key_code::_0 || k.key == key_code::kp_0) && !(k.modifiers & el::mod_shift))
        {
            StepZoom(0);
            return true;
        }
    }

    // The layout designer, over the page, has keys of its own and none of the page's.
    if (mLayoutEditor)
    {
        return !(mFilePicker || mDropdown || mThemeFlyout || mOverlay) && LayoutEditorKey(k);
    }

    // Under a menu or dialog the page's shortcuts are off, as the web UI's are under a modal.
    if (mFilePicker || mDropdown || mThemeFlyout || mOverlay || !mState.activePreset)
    {
        return false;
    }

    if (CommandHeld(k.modifiers))
    {
        if (k.key == key_code::z)
        {
            if (k.modifiers & el::mod_shift)
            {
                RedoChain();
            }
            else
            {
                UndoChain();
            }

            return true;
        }

        if (k.key == key_code::y)
        {
            RedoChain();
            return true;
        }

        return false;
    }

    // Alt+Left and Alt+Right move the chosen effect one place, as its menu's Move earlier and
    // Move later (a scene chip takes them itself).
    if ((k.modifiers & el::mod_alt) && !(k.modifiers & (el::mod_control | el::mod_super)) &&
        (k.key == key_code::left || k.key == key_code::right) && mChainFocused)
    {
        if (const auto* chosen = SelectedNode())
        {
            if (const auto target = MoveTarget(chosen->id, k.key == key_code::left ? -1 : 1); !target.empty())
            {
                mSession.Commands().MoveNode(chosen->id, target);
            }

            return true;
        }
    }

    if (k.modifiers & (el::mod_alt | el::mod_control | el::mod_super))
    {
        return false;
    }

    // While a model or IR is being auditioned: Up and Down step through its list, Enter keeps it.
    if (AuditionKey(k))
    {
        return true;
    }

    // Models & IRs: Up and Down move its highlight, Enter listens to the row, Space ticks it.
    if (mPage == Page::Tones && mTonesSection == TonesSection::ModelsIrs && mModelsIrs && mModelsIrs->Key(k))
    {
        return true;
    }

    const auto* node = mChainFocused ? SelectedNode() : nullptr;
    auto& commands = mSession.Commands();

    switch (k.key)
    {
    case key_code::space: {
        if (repeat)
        {
            return true;
        }

        if (node != nullptr && !guitarfx::uiclient::IsSplitterType(node->type) &&
            !guitarfx::uiclient::IsMixerType(node->type))
        {
            commands.SetNodeBypassed(node->id, node->enabled);
            return true;
        }

        TapTempo();
        return true;
    }

    case key_code::_delete:
    case key_code::backspace: {
        if (repeat)
        {
            return false;
        }

        // A focused chain card takes Delete/Backspace before the Pads page's pad-clear shortcut.
        if (node != nullptr)
        {
            return RemoveChainNode(node->id);
        }

        // On the pads, Delete clears the pad playing (asking first), as the web UI's.
        if (mPage == Page::Pads && k.key == key_code::_delete)
        {
            ClearSetlistPad(mState.setlistCursor);
            return true;
        }

        return false;
    }

    case key_code::f2: {
        const auto* scene = mState.ActiveScene();

        if (scene == nullptr || mState.activePreset->scenes.size() < 2)
        {
            return false;
        }

        const std::string id = scene->id;
        OpenPrompt(Tr("common.renameScene"), scene->title, Tr("common.rename"),
                   [this, id](const std::string& entered) { mSession.Commands().RenameScene(id, entered); });
        return true;
    }

    default:
        return false;
    }
}
} // namespace nanoq::ui
