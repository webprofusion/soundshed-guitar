// Before a preset with changes makes way for another: Save, Don't save or Cancel. Save goes on only
// once the engine has the changes, so a save that fails, or a save dialog that is closed, leaves the
// player where they were. In a Multi-Rig mix it saves every rig that has changes, one after another.
// The same question (AskToSave) guards a layout, a loop and a recorded take.

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/PresetBrowse.h"

#include <algorithm>

namespace nanoq::ui
{
void Shell::AskToSave(const std::string& question, std::function<void()> save, std::function<void()> drop)
{
    const float width = std::min(460.0f, std::max(240.0f, ViewSize().x - 48.0f));
    auto body = std::make_shared<Paragraph>(mTheme, question, width - 40.0f, metrics::kTextSize);
    body->Colour(mTheme.ModalTextSecondary());
    const auto answer = [this](std::function<void()> then) {
        return [this, then = std::move(then)] {
            DismissOverlay();

            if (then)
            {
                then();
            }
        };
    };
    mNextOverlayInterrupts = true;
    ShowDialog({.title = Tr("common.unsavedChanges"),
                .body = Col({body, Stretch()}),
                .actions = {DialogButton(Tr("common.cancel"), answer({}), false),
                            DialogButton(Tr("common.dontSave"), answer(std::move(drop)), false),
                            DialogButton(Tr("common.save"), answer(std::move(save)), true)},
                .width = width,
                .height = kDialogHeaderHeight + kDialogFooterHeight + 36.0f + std::max(50.0f, body->Height()),
                .description = question});
}

void Shell::KeepChangesThen(std::function<void()> proceed, const std::string& rigId)
{
    const auto unsaved = guitarfx::uiclient::NextUnsavedPreset(mState, rigId);

    if (unsaved.empty())
    {
        proceed();
        return;
    }

    const auto* summary = mState.FindPresetSummary(unsaved);
    const auto name = summary != nullptr    ? summary->name
                      : mState.activePreset ? mState.activePreset->name
                                            : std::string(Tr("presets.thisPreset"));
    // The dialog this was asked from goes with the answer; a page the bars are used over stays.
    const std::weak_ptr<el::element> asker = PageOnTop() && mFromFrame ? nullptr : mOverlay;
    const auto closeAsker = [this, asker] {
        if (mOverlay && asker.lock() == mOverlay)
        {
            CloseOverlay();
        }
        else
        {
            CloseOverlayLayer(asker);
        }
    };
    AskToSave(
        Tr("presets.saveTheChangesTo", {{"name", name}}),
        [this, proceed, rigId, closeAsker] {
            closeAsker();
            mKeptChanges = KeptChanges{proceed, rigId, {}, {}, UiSession::Now()};
        },
        [proceed, closeAsker] {
            closeAsker();
            proceed();
        });
}

void Shell::SyncKeptChanges()
{
    // A loop, saved by an engine that says so (or, with an error toast, that it could not be).
    if (mOnceSaved)
    {
        constexpr double kLongestSave = 30.0; // a long loop of many layers is a lot of audio to write

        if (mOnceSaved->saved())
        {
            const auto proceed = std::move(mOnceSaved->proceed);
            mOnceSaved.reset();
            proceed();
        }
        else if (UiSession::Now() - mOnceSaved->since > kLongestSave)
        {
            mOnceSaved.reset();
        }
    }

    if (!mKeptChanges)
    {
        return;
    }

    const auto next = guitarfx::uiclient::NextUnsavedPreset(mState, mKeptChanges->rigId);

    if (next.empty())
    {
        const auto proceed = std::move(mKeptChanges->proceed);
        mKeptChanges.reset();
        proceed();
        return;
    }

    // An engine that never answers must not make the player's next save jump to another preset.
    constexpr double kGiveUpSeconds = 5.0;
    const double now = UiSession::Now();

    if (mOverlay && !PageOnTop())
    {
        mKeptChanges->since = now; // the save dialog takes as long as it takes
    }
    else if (now - mKeptChanges->since > kGiveUpSeconds)
    {
        mKeptChanges.reset();
        return;
    }

    if (next == mKeptChanges->saving)
    {
        return;
    }

    // Only the rig being edited can be saved.
    if (next != mState.activePresetId)
    {
        if (next != mKeptChanges->focused)
        {
            mKeptChanges->focused = next;
            mSession.Commands().FocusMixerPreset(next);
        }

        return;
    }

    mKeptChanges->saving = next;
    mKeptChanges->since = now;
    SaveActivePreset(false);
}

void Shell::ConfirmAppClose()
{
    mSession.Commands().AnswerAppClose(false);

    // Closed again over the question: it is still the one to answer.
    if (mOverlay && mCloseQuestion.lock() == mOverlay)
    {
        return;
    }

    mFromFrame = true; // not a page's question
    KeepChangesThen([this] { mSession.Commands().AnswerAppClose(true); });
    mCloseQuestion = mOverlayKind.asks ? mOverlay : nullptr;
}

void Shell::RemoveRig(const std::string& presetId)
{
    KeepChangesThen(
        [this, presetId] {
            // A factory rig's changes were saved as a copy, which took its place in the mix and is
            // the one being edited.
            const auto& mix = mState.mixer.activePresetIds;
            const bool there = std::find(mix.begin(), mix.end(), presetId) != mix.end();
            mSession.Commands().RemoveActivePreset(there ? presetId : mState.activePresetId);
        },
        presetId);
}
} // namespace nanoq::ui
