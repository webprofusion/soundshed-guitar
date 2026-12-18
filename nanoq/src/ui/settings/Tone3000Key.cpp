// Tone3000Key.cpp - the player's own Tone3000 API key, for when the relay is off (the web UI's
// tone3000Settings.ts Save, and tone3000-required-modal.html over a shared preset's install).
// The key typed in is tried first (ToneService::VerifyTone3000Key starts a session with it), and
// kept only when Tone3000 takes it; it is never shown again, only that one is stored.

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/Tone3000.h"

#include <algorithm>

namespace nanoq::ui
{
void Shell::OpenTone3000KeyDialog(bool required, std::function<void()> proceed, std::function<void()> cancel)
{
    const float width = std::min(480.0f, std::max(240.0f, ViewSize().x - 48.0f)); // as Dialogs.cpp's DialogWidth
    const float textWidth = width - 40.0f;
    auto [boxElement, box] = el::input_box(Tr("tone3000.enterYourTone3000ApiKey"), Font(Weight::Regular), 1.0f);
    // Shown as bullets, as the web's password field (patches/elements-text-box-mask.patch).
    box->masked(true);
    auto status = std::make_shared<Text>(mTheme, "", 12.0f);
    status->Colour(mTheme.ModalTextSecondary());
    // Set once a key is being tried: a second Save waits for the first.
    auto busy = std::make_shared<bool>(false);
    // Closing the dialog any other way than Save is Cancel Import.
    auto settled = std::make_shared<bool>(false);
    auto cancelOnce = [settled, cancel] {
        if (!*settled)
        {
            *settled = true;

            if (cancel)
            {
                cancel();
            }
        }
    };

    auto save = [this, weakBox = std::weak_ptr<el::basic_input_box>(box), status, busy, settled, proceed, required] {
        const auto input = weakBox.lock();

        if (!input || *settled)
        {
            return;
        }

        auto key = input->get_utf8();
        const auto first = key.find_first_not_of(" \t\r\n");
        key =
            first == std::string::npos ? std::string() : key.substr(first, key.find_last_not_of(" \t\r\n") - first + 1);

        if (key.empty() || *busy)
        {
            if (key.empty())
            {
                status->Set(Tr("tone3000.tone3000ApiKeyRequired"));
                status->Colour(mTheme.Error());
                mSession.Repaint(*status);
            }

            return;
        }

        *busy = true;
        status->Set(Tr("tone3000.verifyingTone3000ApiKey"));
        status->Colour(mTheme.ModalTextSecondary());
        mSession.Repaint(*status);
        mSession.Tones().VerifyTone3000Key(key, [this, alive = std::weak_ptr<bool>(mAlive), key, status, busy, settled,
                                                 proceed, required](bool ok, const std::string& error) {
            *busy = false;

            if (!alive.lock() || *settled)
            {
                return;
            }

            if (!ok)
            {
                status->Set(error.empty() ? std::string(Tr("tone3000.tone3000ApiKeyIsInvalid")) : error);
                status->Colour(mTheme.Error());
                mSession.Repaint(*status);
                return;
            }

            mSession.Commands().SetSetting(guitarfx::uiclient::tone3000::kApiKeySetting, key);
            *settled = true;
            DismissOverlay();
            ShowToast(Tr("tone3000.tone3000ApiKeySaved"), {}, false);

            if (required && proceed)
            {
                proceed();
            }
        });
    };

    box->on_enter = [save](std::string_view) {
        save();
        return true;
    };
    box->on_escape = [this, cancelOnce] {
        cancelOnce();
        DismissOverlay();
    };

    std::vector<Ptr> body;
    const auto paragraph = [&](const std::string& text) {
        auto p = std::make_shared<Paragraph>(mTheme, text, textWidth, 13.0f);
        p->Colour(mTheme.ModalTextSecondary());
        body.push_back(Row({el::share(el::hold_any(p)), Stretch()}));
        body.push_back(VGap(10));
    };

    if (required)
    {
        paragraph(Tr("tone3000.thisSharedPresetIncludesTone3000"));
    }

    paragraph(Tr("tone3000.youNeedYourOwnTone3000Api"));

    {
        auto label = std::make_shared<Text>(mTheme, TrUpper("tone3000.tone3000ApiKey"), 11.0f, Weight::SemiBold);
        label->Colour(mTheme.ModalTextSecondary());
        body.push_back(FixedHeight(20, Middle(label)));
        body.push_back(FixedHeight(40, el::share(std::move(boxElement))));
        body.push_back(VGap(6));
        body.push_back(FixedHeight(20, Middle(status)));
    }

    std::vector<Ptr> actions;

    if (required)
    {
        actions.push_back(DialogButton(
            Tr("tone3000.cancelImport"),
            [this, cancelOnce] {
                cancelOnce();
                DismissOverlay();
            },
            false));
        actions.push_back(DialogButton(
            Tr("tone3000.openSettings"),
            [this, cancelOnce] {
                cancelOnce();
                CloseOverlay();
                mSettingsSection = SettingsSection::General;
                ShowPage(Page::Settings);
            },
            false));
        actions.push_back(DialogButton(Tr("tone3000.saveKeyAndContinue"), save, true));
    }
    else
    {
        actions.push_back(DialogButton(
            Tr("common.cancel"),
            [this, cancelOnce] {
                cancelOnce();
                DismissOverlay();
            },
            false));
        actions.push_back(DialogButton(Tr("common.save"), save, true));
    }

    mNextOverlayInterrupts = true;
    ShowDialog({.title = required ? Tr("tone3000.tone3000ApiKeyRequired") : Tr("tone3000.tone3000ApiKey"),
                .body = Col(body),
                .actions = std::move(actions),
                .width = width,
                .height = kDialogHeaderHeight + kDialogFooterHeight + (required ? 210.0f : 170.0f),
                .onClose = [this, cancelOnce] {
                    cancelOnce();
                    DismissOverlay();
                }});
    mOnOverlayClosed = cancelOnce;
}
} // namespace nanoq::ui
