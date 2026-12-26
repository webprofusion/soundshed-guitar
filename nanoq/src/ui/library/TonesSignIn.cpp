// Signing in to Community, in two steps: an email, then the code sent to it (as the web UI's
// Account dialog does it, account.ts). What asked for it, such as Publish, goes on afterwards.

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"

#include <algorithm>
#include <memory>
#include <string>
#include <utility>
#include <vector>

namespace nanoq::ui
{
namespace tones = guitarfx::uiclient::tones;

namespace
{
std::string Trimmed(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t\r\n");
    return first == std::string::npos ? std::string()
                                      : text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}
} // namespace

void Shell::OpenToneSignIn(SignInRequest request, const std::string& sentTo)
{
    struct Step
    {
        std::shared_ptr<el::basic_input_box> box;
        std::shared_ptr<Text> status;
        std::shared_ptr<Button> go;
        bool busy = false;
        bool closed = false;
    };

    // The second step once a code is on its way to `sentTo`.
    const bool code = !sentTo.empty();
    auto step = std::make_shared<Step>();
    const std::weak_ptr<Step> weak = step;
    const float width = std::min(440.0f, std::max(240.0f, ViewSize().x - 48.0f));
    const std::string message = code                 ? Tr("toneSharing.weSentACodeTo", {{"email", sentTo}})
                                : request.publishing ? std::string(Tr("toneSharing.signInToPublish"))
                                                     : std::string(Tr("toneSharing.signInWithYourEmail"));
    auto text = std::make_shared<Paragraph>(mTheme, message, width - 40.0f, metrics::kTextSize);
    text->Colour(mTheme.ModalTextSecondary());
    auto label =
        std::make_shared<Text>(mTheme, code ? Tr("app.oneTimeCode") : Tr("common.email"), 11.0f, Weight::SemiBold);
    label->Colour(mTheme.ModalText());
    auto [element, box] =
        TextField(code ? std::string(Tr("app.enterCodeFromEmail")) : "you@example.com", Font(Weight::Regular));
    step->box = box;
    step->box->set_text(code ? std::string() : request.email);
    step->status = std::make_shared<Text>(mTheme, "", 12.0f);
    step->status->Colour(mTheme.Error());
    step->go = DialogButton(code ? Tr("common.signIn") : Tr("common.sendCode"), {}, true);

    const auto complete = [code](const std::string& typed) {
        return code ? !typed.empty() : typed.find('@') != std::string::npos;
    };
    // While the server is asked, nothing can be sent twice.
    const auto show = [this, weak, complete](bool busy, const std::string& status) {
        if (const auto s = weak.lock())
        {
            s->busy = busy;
            s->go->Enabled(!busy && complete(Trimmed(s->box->get_utf8())));
            s->status->Set(status);
            s->status->Colour(busy ? mTheme.TextSecondary() : mTheme.Error());
            mSession.View().refresh();
        }
    };
    const auto submit = [this, weak, alive = std::weak_ptr<bool>(mAlive), show, complete, code, request, sentTo] {
        const auto s = weak.lock();

        if (!s || s->busy)
        {
            return;
        }

        const auto typed = Trimmed(s->box->get_utf8());

        if (!complete(typed))
        {
            return;
        }

        show(true, code ? Tr("common.signingIn") : Tr("common.sendingCode"));
        const auto answered = [this, weak, alive, show, code, request, typed](const tones::Response& r) mutable {
            const auto s = weak.lock();

            if (!alive.lock() || !s || s->closed)
            {
                return;
            }

            if (!r.ok)
            {
                show(false, code ? Tr("toneSharing.signInFailed", {{"message", r.error}})
                                 : Tr("toneSharing.sendCodeFailed", {{"message", r.error}}));
                return;
            }

            if (!code)
            {
                request.email = typed;
                OpenToneSignIn(request, typed);
                return;
            }

            DismissOverlay();
            LoadTones(false); // My Content's lists, now there is someone to list them for
            Mark(kPage);

            if (request.then)
            {
                request.then();
            }
        };

        if (code)
        {
            mSession.Tones().VerifyCode(sentTo, typed, answered);
        }
        else
        {
            mSession.Tones().RequestCode(typed, answered);
        }
    };
    step->box->on_text = [weak, show](std::string_view) {
        if (const auto s = weak.lock(); s && !s->busy)
        {
            show(false, {});
        }
    };
    step->box->on_enter = [submit](std::string_view) {
        submit();
        return true;
    };
    step->go->OnClick(submit);
    step->go->Enabled(complete(Trimmed(step->box->get_utf8())));

    DialogParts parts;
    parts.title = Tr("common.signIn");
    parts.body = Col({text, VGap(14), FixedHeight(20, label), FixedHeight(36, PadXY(0, 2, element)), VGap(6),
                      FixedHeight(20, step->status), Stretch()});
    parts.actions = {DialogButton(Tr("common.cancel"), [this] { DismissOverlay(); }, false), step->go};
    parts.width = width;
    parts.height = kDialogHeaderHeight + kDialogFooterHeight + 36.0f + text->Height() + 14.0f + 82.0f;
    parts.description = message;

    if (code)
    {
        parts.footerLeft =
            DialogButton(Tr("toneSharing.useAnotherEmail"), [this, request] { OpenToneSignIn(request); }, false);
    }

    ShowDialog(std::move(parts));
    mOnOverlayClosed = [step] { step->closed = true; };
}
} // namespace nanoq::ui
