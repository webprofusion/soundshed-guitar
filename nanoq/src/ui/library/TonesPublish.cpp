// TonesPublish.cpp - Publishing presets and authoring packs in Nano Q, following the web UI's
// Tone Sharing modals (tone-sharing-publish-modal.html, tone-sharing-pack-modal.html,
// tone-sharing-consent-modal.html; publish.ts, packEditor.ts, folderPack.ts, consent.ts).

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/Spinner.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/ToneSharing.h"

#include <algorithm>
#include <set>
#include <utility>

namespace nanoq::ui
{
namespace tones = guitarfx::uiclient::tones;
using guitarfx::uiclient::ToneService;

namespace
{
std::string Trimmed(std::string text)
{
    const auto first = text.find_first_not_of(" \t\r\n");

    if (first == std::string::npos)
    {
        return {};
    }

    return text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}

/// Clickable tag chip for the Publish Preset modal's tag picker (.tone-sharing-tag-chip).
class PublishTagChip final : public Pressable
{
  public:
    PublishTagChip(const Theme& theme, std::string tag, bool active)
        : mTheme(theme), mTag(std::move(tag)), mActive(active)
    {
    }

    void SetActive(bool active)
    {
        mActive = active;
    }

    [[nodiscard]] bool Active() const noexcept
    {
        return mActive;
    }

    void SetEnabled(bool enabled)
    {
        mEnabled = enabled;
    }

    [[nodiscard]] const std::string& Tag() const noexcept
    {
        return mTag;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::CheckBox;
        info.name = NameOr(mTag);
        info.toggled = mActive ? 1 : 0;
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float w = MeasureTextWidth(mTag, ChipFont()) + 18.0f;
        return {{w, 24.0f}, {w, 24.0f}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const float fade = mEnabled ? 1.0f : 0.5f;

        cnv.fill_style(
            (mActive ? mTheme.Accent().opacity(0.22f) : (mHover && mEnabled ? mTheme.ButtonBg() : mTheme.Input()))
                .opacity(fade));
        cnv.fill_round_rect(b, 12.0f);
        cnv.stroke_style((mActive ? mTheme.Accent() : mTheme.Border()).opacity(fade));
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 11.5f);
        FillText(cnv, mTag, ChipFont(), (mActive ? mTheme.Ink() : mTheme.TextSecondary()).opacity(fade), b,
                 HAlign::Centre);
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (!mEnabled)
        {
            return false;
        }

        return Pressable::click(ctx, btn);
    }

  private:
    static el::font_descr ChipFont()
    {
        return Font(Weight::Medium).size(11.0f);
    }

    const Theme& mTheme;
    std::string mTag;
    bool mActive = false;
    bool mEnabled = true;
};

constexpr const char* kPublishPage = "publishPreset"; // DialogParts::page
constexpr const char* kPackPage = "pack";

// Either form on a page too low for one column (BuildLowForm).
constexpr float kLowFormGap = 20.0f;
constexpr float kLowFormPadY = 6.0f;
constexpr float kLowFormStatus = 20.0f;

/// Wraps a vector of PublishTagChips into horizontal rows fitting within `maxWidth`.
Ptr WrapTagChips(const std::vector<std::shared_ptr<PublishTagChip>>& chips, float maxWidth)
{
    std::vector<Ptr> rows;
    std::vector<Ptr> line;
    float x = 0.0f;
    constexpr float kGap = 6.0f;
    const auto font = Font(Weight::Medium).size(11.0f);

    for (const auto& chip : chips)
    {
        const float w = MeasureTextWidth(chip->Tag(), font) + 18.0f;

        if (!line.empty() && x + kGap + w > maxWidth)
        {
            line.push_back(Stretch());
            rows.push_back(FixedHeight(24.0f, Row(std::move(line))));
            rows.push_back(VGap(5.0f));
            line.clear();
            x = 0.0f;
        }

        if (!line.empty())
        {
            line.push_back(HGap(kGap));
            x += kGap;
        }

        line.push_back(chip);
        x += w;
    }

    if (!line.empty())
    {
        line.push_back(Stretch());
        rows.push_back(FixedHeight(24.0f, Row(std::move(line))));
    }

    return Col(std::move(rows));
}

/// Collects every preset summary that lives in `folder` or any of its nested subfolders.
void CollectFolderPresetIds(const guitarfx::uiclient::PresetFolder& folder, std::vector<std::string>& out,
                            std::set<std::string>& seen)
{
    for (const auto& id : folder.presetIds)
    {
        if (!id.empty() && seen.insert(id).second)
        {
            out.push_back(id);
        }
    }

    for (const auto& child : folder.children)
    {
        CollectFolderPresetIds(child, out, seen);
    }
}
} // namespace

// ── Share Preset Terms (consent.ts) ─────────────────────────────────────────────

void Shell::EnsurePublishConsent(std::function<void()> onAccepted,
                                 std::function<void(const std::string& reason)> onCancelled)
{
    auto& service = mSession.Tones();

    if (!service.HasSession())
    {
        if (onCancelled)
        {
            onCancelled(Tr("toneSharing.signInFirst"));
        }

        return;
    }

    service.CheckPublishConsent(
        [this, alive = std::weak_ptr<bool>(mAlive), onAccepted = std::move(onAccepted),
         onCancelled = std::move(onCancelled)](const std::optional<ToneService::ConsentStatus>& status,
                                               const std::string& error) mutable {
            if (!alive.lock())
            {
                return;
            }

            if (!error.empty() || !status)
            {
                if (onCancelled)
                {
                    onCancelled(error.empty() ? Tr("toneSharing.couldNotCheckPublishingTerms") : error);
                }

                return;
            }

            if (status->accepted)
            {
                if (onAccepted)
                {
                    onAccepted();
                }

                return;
            }

            // Stack the Share Preset Terms modal over the caller's dialog so accepting or cancelling
            // returns straight to it with all form inputs intact.
            auto body = std::make_shared<Paragraph>(mTheme, Tr("app.communityPresetsArePublishedUnder"), 440.0f, 12.5f);
            body->Colour(mTheme.ModalText());

            auto checkbox = std::make_shared<CheckBox>(mTheme, Tr("app.iAgreeToPublishThis"), 11.5f);
            auto statusText = std::make_shared<Text>(mTheme, "", 11.5f);
            statusText->Colour(mTheme.TextSecondary());

            auto settled = std::make_shared<bool>(false);
            auto cancelAction = [this, settled, onCancelled] {
                if (*settled)
                {
                    return;
                }

                *settled = true;
                DismissOverlay();

                if (onCancelled)
                {
                    onCancelled(Tr("toneSharing.toneSharingConsentIsRequired"));
                }
            };

            auto cancelBtn = DialogButton(Tr("common.cancel"), cancelAction, false);
            auto acceptBtn = DialogButton(Tr("app.agreeAndContinue"), {}, true);
            acceptBtn->Enabled(false);

            checkbox->onClick = [this, weakCb = std::weak_ptr<CheckBox>(checkbox),
                                 weakAccept = std::weak_ptr<Button>(acceptBtn)] {
                if (const auto cb = weakCb.lock())
                {
                    cb->Set(!cb->Checked());

                    if (const auto btn = weakAccept.lock())
                    {
                        btn->Enabled(cb->Checked());
                    }

                    mSession.View().refresh();
                }
            };

            acceptBtn->OnClick([this, alive, settled, statusText, weakAccept = std::weak_ptr<Button>(acceptBtn),
                                weakCancel = std::weak_ptr<Button>(cancelBtn), onAccepted, onCancelled] {
                if (*settled)
                {
                    return;
                }

                if (const auto btn = weakAccept.lock())
                {
                    btn->Enabled(false);
                }

                if (const auto btn = weakCancel.lock())
                {
                    btn->Enabled(false);
                }

                statusText->Set(Tr("toneSharing.recordingAgreement"));
                mSession.View().refresh();

                mSession.Tones().AcceptPublishConsent(
                    [this, alive, settled, statusText, weakAccept, weakCancel, onAccepted,
                     onCancelled](const std::optional<ToneService::ConsentStatus>& stored, const std::string& err) {
                        if (!alive.lock() || *settled)
                        {
                            return;
                        }

                        if (!err.empty() || !stored)
                        {
                            statusText->Set(err.empty() ? Tr("toneSharing.couldNotRecordConsent") : err);

                            if (const auto btn = weakAccept.lock())
                            {
                                btn->Enabled(true);
                            }

                            if (const auto btn = weakCancel.lock())
                            {
                                btn->Enabled(true);
                            }

                            mSession.View().refresh();
                            return;
                        }

                        *settled = true;
                        DismissOverlay();

                        if (onAccepted)
                        {
                            onAccepted();
                        }
                    });
            });

            mNextOverlayInterrupts = true;
            ShowDialog({.title = Tr("app.sharePresetTerms"),
                        .body = Col({body, VGap(12), FixedHeight(24, checkbox), VGap(8), FixedHeight(20, statusText)}),
                        .actions = {cancelBtn, acceptBtn},
                        .width = 500.0f,
                        .height = 290.0f,
                        .onClose = cancelAction});
            mOnOverlayClosed = [settled, onCancelled] {
                if (!*settled)
                {
                    *settled = true;

                    if (onCancelled)
                    {
                        onCancelled(Tr("toneSharing.toneSharingConsentIsRequired"));
                    }
                }
            };
        });
}

// ── Publish Preset (presets/actions.ts, toneSharingPanel/publish.ts) ────────────

void Shell::OpenPublishPresetFlow()
{
    if (!mState.activePreset)
    {
        ShowToast(Tr("common.noPreset"), Tr("toneSharing.selectAPresetToPublish"), true);
        return;
    }

    if (tones::IsPresetRepublishBlocked(mState.appSettings, mState.activePreset->id))
    {
        ShowToast(Tr("presets.saveAsFirst"), Tr("presets.importedToneSharingPresetsNeed"), true);
        return;
    }

    if (!mSession.Tones().HasSession())
    {
        OpenToneSignIn({true, [this] { OpenPublishPresetFlow(); }, {}});
        return;
    }

    OpenPublishPresetModal();
}

void Shell::OpenPublishPresetModal()
{
    // Filled in already, under another page: back to it, as it was left.
    if (RaisePage(kPublishPage))
    {
        return;
    }

    if (!mState.activePreset)
    {
        ShowToast(Tr("common.noPreset"), Tr("toneSharing.selectAPresetToPublish"), true);
        return;
    }

    const guitarfx::Preset activePreset = *mState.activePreset;
    const std::string presetId = activePreset.id;

    struct PublishModalState
    {
        bool busy = false;
        bool closed = false; // the dialog went (Esc, another dialog): a reply still on its way does nothing
        std::weak_ptr<el::element> layer; // the dialog
        bool addToNewPack = false;
        std::string assignPackId;
        std::string assignPackTitle;
        std::vector<tones::Tone> draftPacks;
        std::vector<tones::Tone> myItems;
    };

    auto st = std::make_shared<PublishModalState>();
    st->myItems = mToneMine;

    const auto label = [this](const char* text) {
        auto l = std::make_shared<Text>(mTheme, text, 11.5f, Weight::Medium);
        l->Colour(mTheme.ModalTextSecondary());
        return FixedHeight(20, l);
    };

    auto [titleEl, titleBox] = TextField(Tr("toneSharing.myHeavyRhythm"), Font(Weight::Regular));
    titleBox->set_text(activePreset.name);

    auto descBox = el::share(el::basic_text_box(activePreset.description, Font(Weight::Regular)));
    auto descFace = Rounded(mTheme.Tertiary(), 3.0f,
                            VScroll(el::share(el::margin(el::rect{10.0f, 8.0f, 10.0f, 8.0f}, el::hold(descBox)))));

    // Tag chips from StandardTags(), pre-selecting the preset's tags.
    std::set<std::string> initialTags(activePreset.tags.begin(), activePreset.tags.end());
    std::vector<std::shared_ptr<PublishTagChip>> tagChips;

    for (const auto& tag : tones::StandardTags())
    {
        auto chip = std::make_shared<PublishTagChip>(mTheme, tag, initialTags.count(tag) > 0);
        chip->onClick = [this, weakChip = std::weak_ptr<PublishTagChip>(chip)] {
            if (const auto c = weakChip.lock())
            {
                c->SetActive(!c->Active());
                mSession.View().refresh();
            }
        };
        tagChips.push_back(std::move(chip));
    }

    // Add to pack after publishing (optional): + New Pack toggle and existing draft pack selector.
    auto newPackBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    newPackBtn->Size(108, 28).Label(Tr("toneSharing.newPack"), 11.0f);

    auto draftPackBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    draftPackBtn->Size(240, 28).Label(Tr("toneSharing.orAddToExistingDraft"), 11.0f).Caret(true);

    newPackBtn->onClick = [this, st, weakNew = std::weak_ptr<IconButton>(newPackBtn),
                           weakDraft = std::weak_ptr<IconButton>(draftPackBtn)] {
        if (st->busy)
        {
            return;
        }

        st->addToNewPack = !st->addToNewPack;

        if (st->addToNewPack)
        {
            st->assignPackId.clear();
            st->assignPackTitle.clear();

            if (const auto d = weakDraft.lock())
            {
                d->Label(Tr("toneSharing.orAddToExistingDraft"), 11.0f);
            }
        }

        if (const auto b = weakNew.lock())
        {
            b->Lit(st->addToNewPack);
        }

        mSession.View().refresh();
    };

    draftPackBtn->onClick = [this, st, weakNew = std::weak_ptr<IconButton>(newPackBtn),
                             weakDraft = std::weak_ptr<IconButton>(draftPackBtn)] {
        if (st->busy)
        {
            return;
        }

        const auto d = weakDraft.lock();

        if (!d)
        {
            return;
        }

        std::vector<MenuItem> items;
        items.push_back({Tr("common.none"), st->assignPackId.empty(), false, [this, st, weakDraft] {
                             st->assignPackId.clear();
                             st->assignPackTitle.clear();

                             if (const auto b = weakDraft.lock())
                             {
                                 b->Label(Tr("toneSharing.orAddToExistingDraft"), 11.0f);
                             }

                             mSession.View().refresh();
                         }});

        for (const auto& pack : st->draftPacks)
        {
            items.push_back({pack.title, st->assignPackId == pack.id, false, [this, st, pack, weakNew, weakDraft] {
                                 st->assignPackId = pack.id;
                                 st->assignPackTitle = pack.title;
                                 st->addToNewPack = false;

                                 if (const auto n = weakNew.lock())
                                 {
                                     n->Lit(false);
                                 }

                                 if (const auto b = weakDraft.lock())
                                 {
                                     b->Label(pack.title, 11.0f);
                                 }

                                 mSession.View().refresh();
                             }});
        }

        OpenDropdown(d->Bounds(), std::move(items), 240.0f);
    };

    auto statusText = std::make_shared<Text>(
        mTheme,
        Tr("toneSharing.publishing",
           {{"activePreset", (activePreset.name.empty() ? activePreset.id : activePreset.name)}}),
        11.5f);
    statusText->Colour(mTheme.ModalTextSecondary());

    auto progressText = std::make_shared<Text>(mTheme, "", 11.5f);
    progressText->Colour(mTheme.Accent());

    auto cancelBtn = DialogButton(Tr("common.cancel"), {}, false);
    auto submitBtn = DialogButton(Tr("toneSharing.uploadPublish"), {}, true);

    const bool republishBlocked = tones::IsPresetRepublishBlocked(mState.appSettings, presetId);
    const std::string chainProblem =
        tones::SummarizeSignalChainIssues(tones::ValidatePresetSignalChain(activePreset, mState));

    if (const auto match = tones::FindPublishedItemForPreset(presetId, activePreset.name, st->myItems);
        match && match->match == tones::PublishedItemMatch::Kind::Preset)
    {
        submitBtn->Set(Tr("toneSharing.updatePublishedPreset"));
        statusText->Set(Tr("toneSharing.alreadyOnToneSharingAs", {{"title", match->item.title}}));
    }

    if (republishBlocked)
    {
        statusText->Set(Tr("toneSharing.thisPresetCameFromTone"));
        submitBtn->Enabled(false);
    }
    else if (!chainProblem.empty())
    {
        statusText->Set(Tr("toneSharing.cantPublishYet", {{"chainProblem", chainProblem}}));
        submitBtn->Enabled(false);
    }

    auto setBusy = [this, st, tagChips, weakSubmit = std::weak_ptr<Button>(submitBtn),
                    weakCancel = std::weak_ptr<Button>(cancelBtn), weakNew = std::weak_ptr<IconButton>(newPackBtn),
                    weakDraft = std::weak_ptr<IconButton>(draftPackBtn),
                    progressText](bool busy, const std::string& msg) {
        st->busy = busy;

        if (const auto b = weakSubmit.lock())
        {
            b->Enabled(!busy);
        }

        if (const auto b = weakCancel.lock())
        {
            b->Enabled(!busy);
        }

        if (const auto b = weakNew.lock())
        {
            b->Disabled(busy);
        }

        if (const auto b = weakDraft.lock())
        {
            b->Disabled(busy);
        }

        for (const auto& chip : tagChips)
        {
            chip->SetEnabled(!busy);
        }

        progressText->Set(busy ? msg : std::string{});
        mSession.View().refresh();
    };

    cancelBtn->OnClick([this, st] {
        if (!st->busy)
        {
            st->closed = true;
            DismissOverlay();
        }
    });

    // Fetch draft packs and latest myItems in the background while the modal is open.
    mSession.Tones().Get(tones::kMyPacksPath, [st, alive = std::weak_ptr<bool>(mAlive)](const tones::Response& r) {
        if (!alive.lock() || !r.ok)
        {
            return;
        }

        st->draftPacks.clear();

        for (auto& pack : tones::ParsePacks(r.data))
        {
            if (pack.moderationStatus == "draft")
            {
                st->draftPacks.push_back(std::move(pack));
            }
        }
    });

    mSession.Tones().Get(
        tones::kMyItemsPath,
        [this, st, alive = std::weak_ptr<bool>(mAlive), presetId, presetName = activePreset.name, republishBlocked,
         chainProblem, statusText, weakSubmit = std::weak_ptr<Button>(submitBtn)](const tones::Response& r) {
            if (!alive.lock() || !r.ok)
            {
                return;
            }

            st->myItems = tones::ParseItems(r.data);
            mToneMine = st->myItems;

            if (!republishBlocked && chainProblem.empty())
            {
                if (const auto match = tones::FindPublishedItemForPreset(presetId, presetName, st->myItems);
                    match && match->match == tones::PublishedItemMatch::Kind::Preset)
                {
                    if (const auto b = weakSubmit.lock())
                    {
                        b->Set(Tr("toneSharing.updatePublishedPreset"));
                    }

                    statusText->Set(Tr("toneSharing.alreadyOnToneSharingAs", {{"title", match->item.title}}));
                    mSession.View().refresh();
                }
            }
        });

    submitBtn->OnClick([this, alive = std::weak_ptr<bool>(mAlive), st, activePreset, presetId,
                        weakTitle = std::weak_ptr<el::basic_input_box>(titleBox),
                        weakDesc = std::weak_ptr<el::basic_text_box>(descBox), tagChips, statusText, setBusy] {
        if (st->busy)
        {
            return;
        }

        if (!mSession.Tones().HasSession())
        {
            statusText->Set(Tr("toneSharing.signInFirst"));
            mSession.View().refresh();
            return;
        }

        std::string title;

        if (const auto tb = weakTitle.lock())
        {
            title = Trimmed(tb->get_utf8());
        }

        if (title.empty())
        {
            title = !activePreset.name.empty() ? activePreset.name : activePreset.id;
        }

        if (title.empty())
        {
            statusText->Set(Tr("toneSharing.titleIsRequired"));
            mSession.View().refresh();
            return;
        }

        std::string description;

        if (const auto db = weakDesc.lock())
        {
            description = Trimmed(db->get_utf8());
        }

        std::vector<std::string> selectedTags;

        for (const auto& chip : tagChips)
        {
            if (chip->Active())
            {
                selectedTags.push_back(chip->Tag());
            }
        }

        if (tones::IsPresetRepublishBlocked(mState.appSettings, presetId))
        {
            statusText->Set(Tr("toneSharing.thisPresetCameFromToneSharing"));
            mSession.View().refresh();
            return;
        }

        if (!tones::HasPublishableSignalChain(activePreset))
        {
            statusText->Set(Tr("toneSharing.presetMustHaveASignal"));
            mSession.View().refresh();
            return;
        }

        if (const auto problem =
                tones::SummarizeSignalChainIssues(tones::ValidatePresetSignalChain(activePreset, mState));
            !problem.empty())
        {
            statusText->Set(Tr("toneSharing.cantPublishYet", {{"chainProblem", problem}}));
            mSession.View().refresh();
            return;
        }

        ToneService::PresetPublishMeta meta{title, description, selectedTags};

        // Busy from the click: the consent check and the list of items take two round trips, and
        // a second click in that time would upload twice.
        setBusy(true, {});

        auto runUpload = [this, alive, st, presetId, meta, statusText,
                          setBusy](const std::optional<tones::PublishedItemMatch>& existing) {
            if (st->closed)
            {
                return;
            }

            statusText->Set(Tr("toneSharing.buildingUploadingArchive"));
            setBusy(true, existing ? Tr("toneSharing.updatingPreset") : Tr("toneSharing.uploadingPreset"));

            auto afterUploaded = [this, alive, st, statusText, setBusy](const std::optional<tones::Tone>& item,
                                                                        bool updated, const std::string& err) {
                if (!alive.lock())
                {
                    return;
                }

                if (!err.empty() || !item)
                {
                    setBusy(false, {});
                    statusText->Set(
                        Tr("toneSharing.publishFailed",
                           {{"message", (err.empty() ? std::string(Tr("toneSharing.uploadFailedLower")) : err)}}));
                    mSession.View().refresh();
                    return;
                }

                mSession.Tones().PublishItem(item->id, [this, alive, st, item = *item, updated, statusText,
                                                        setBusy](bool ok, bool live, const std::string& pubErr) {
                    if (!alive.lock())
                    {
                        return;
                    }

                    if (!ok)
                    {
                        setBusy(false, {});
                        statusText->Set(Tr("toneSharing.publishFailed", {{"message", pubErr}}));
                        mSession.View().refresh();
                        return;
                    }

                    const std::string shareUrl = tones::ShareLink(item);
                    el::set_clipboard({{"text/plain", shareUrl}});

                    const bool addToNewPack = st->addToNewPack;
                    const std::string assignPackId = st->assignPackId;

                    setBusy(false, {});

                    // Only this dialog: if it already went, what is open now is someone else's.
                    if (!st->closed)
                    {
                        CloseOverlayLayer(st->layer);
                    }

                    const std::string outcome = updated ? (live ? Tr("toneSharing.publishedPresetUpdated")
                                                                : Tr("toneSharing.presetUpdatedAndSubmittedFor"))
                                                        : (live ? Tr("toneSharing.presetPublished")
                                                                : Tr("toneSharing.presetSubmittedForReviewIt"));
                    ShowToast(outcome, Tr("toneSharing.shareLinkCopied"), false);

                    if (addToNewPack)
                    {
                        OpenPackModal({}, item.id);
                    }
                    else if (!assignPackId.empty())
                    {
                        mSession.Tones().AddItemToExistingPack(
                            assignPackId, item.id, [this, alive](bool packOk, const std::string& packErr) {
                                if (!alive.lock())
                                {
                                    return;
                                }

                                if (packOk)
                                {
                                    ShowToast(Tr("toneSharing.addedToPack"), {}, false);
                                }
                                else
                                {
                                    ShowToast(Tr("toneSharing.packUpdateFailed"), packErr, true);
                                }

                                LoadTones(false);
                                Mark(kPage);
                            });
                    }

                    LoadTones(false);
                    Mark(kPage);
                });
            };

            if (existing)
            {
                mSession.Tones().UpdatePresetItem(
                    existing->item.id, presetId, meta,
                    [afterUploaded](const std::optional<tones::Tone>& item, const std::string& err) {
                        afterUploaded(item, true, err);
                    });
            }
            else
            {
                mSession.Tones().CreatePresetItem(presetId, meta, afterUploaded);
            }
        };

        EnsurePublishConsent(
            [this, alive, st, presetId, presetName = activePreset.name, statusText, runUpload, setBusy] {
                if (!alive.lock() || st->closed)
                {
                    return;
                }

                mSession.Tones().Get(tones::kMyItemsPath, [this, alive, st, presetId, presetName, statusText, runUpload,
                                                           setBusy](const tones::Response& r) {
                    if (!alive.lock() || st->closed)
                    {
                        return;
                    }

                    if (r.ok)
                    {
                        st->myItems = tones::ParseItems(r.data);
                        mToneMine = st->myItems;
                    }

                    const auto existing = tones::FindPublishedItemForPreset(presetId, presetName, st->myItems);

                    if (existing && existing->match == tones::PublishedItemMatch::Kind::Title)
                    {
                        const float width = 460.0f;
                        const std::string detail =
                            Tr("toneSharing.youAlreadyHaveOnTone", {{"title", existing->item.title}});
                        auto body = std::make_shared<Paragraph>(mTheme, detail, width - 40.0f, metrics::kTextSize);
                        body->Colour(mTheme.ModalTextSecondary());
                        const auto notPublished = [this, statusText, setBusy] {
                            DismissOverlay();
                            setBusy(false, {});
                            statusText->Set(Tr("toneSharing.notPublished"));
                            mSession.View().refresh();
                        };
                        mNextOverlayInterrupts = true;
                        ShowDialog({.title = Tr("toneSharing.updatePublishedPreset"),
                                    .body = Col({body, Stretch()}),
                                    .actions = {DialogButton(Tr("common.cancel"), notPublished, false),
                                                DialogButton(
                                                    Tr("common.update"),
                                                    [this, runUpload, existing] {
                                                        DismissOverlay();
                                                        runUpload(existing);
                                                    },
                                                    true)},
                                    .width = width,
                                    .height = 250.0f,
                                    .onClose = notPublished,
                                    .description = detail});
                        return;
                    }

                    runUpload(existing);
                });
            },
            [this, alive, st, statusText, setBusy](const std::string& reason) {
                if (!alive.lock() || st->closed)
                {
                    return;
                }

                setBusy(false, {});
                statusText->Set(Tr("toneSharing.publishCancelled", {{"message", reason}}));
                mSession.View().refresh();
            });
    });

    auto packAssignHeader =
        std::make_shared<Text>(mTheme, Tr("toneSharing.addToPackAfterPublishing"), 11.5f, Weight::Medium);
    packAssignHeader->Colour(mTheme.ModalTextSecondary());

    // The tags wrap to the width there is, and a page too low for one column has two.
    const auto parts = [this, st, tagChips, cancelBtn, submitBtn, titleRow = Ptr(FixedHeight(34, titleEl)),
                        titleLabel = label(Tr("common.title")), descLabel = label(Tr("common.description")),
                        tagsLabel = label(Tr("common.tags")), descFace, packAssignHeader, newPackBtn, draftPackBtn,
                        statusText, progressText]() -> DialogParts {
        const bool low = LowPage();
        const float width = mWide ? 480.0f : low ? LowFormColumn() : PageArea().width() - 40.0f;
        draftPackBtn->Size(std::min(240.0f, width - 116.0f), 28);
        progressText->Hug(low);

        if (low)
        {
            const float height = LowFormHeight();
            return BuildLowForm(
                Tr("common.publishPreset"),
                Col({titleLabel, titleRow, VGap(4), descLabel,
                     FixedHeight(std::max(40.0f, height - 20.0f - 34.0f - 4.0f - 20.0f), descFace)}),
                Col({tagsLabel, WrapTagChips(tagChips, width), VGap(6), FixedHeight(20, packAssignHeader),
                     FixedHeight(28, Row({newPackBtn, HGap(8), draftPackBtn, Stretch()})), Stretch()}),
                statusText, progressText, {cancelBtn, submitBtn});
        }

        const Ptr descEl = FixedHeight(68, descFace);
        std::vector<Ptr> rows{
            titleLabel,
            titleRow,
            VGap(8),
            descLabel,
            descEl,
            VGap(8),
            tagsLabel,
            WrapTagChips(tagChips, width),
            VGap(10),
            FixedHeight(20, packAssignHeader),
            VGap(4),
            FixedHeight(28, Row({newPackBtn, HGap(8), draftPackBtn, Stretch()})),
            VGap(10),
            FixedHeight(20, statusText),
            FixedHeight(18, progressText),
        };
        return {.title = Tr("common.publishPreset"),
                .body = Col(std::move(rows)),
                .actions = {cancelBtn, submitBtn},
                .width = 540.0f,
                .height = 510.0f};
    };

    ShowPageDialog(kPublishPage, parts);
    NameOverlay(Tr("common.publishPreset"), {});
    st->layer = mOverlay;
    mOverlayCancel = [this, st] {
        if (!st->busy)
        {
            CloseOverlay();
        }
    };
    mOnOverlayClosed = [st] { st->closed = true; };
}

// ── Both forms on a phone on its side ───────────────────────────────────────────

float Shell::LowFormColumn() const
{
    return std::floor((PageArea().width() - 2.0f * kDialogPagePadX - kLowFormGap) * 0.5f);
}

float Shell::LowFormHeight() const
{
    return PageArea().height() - PageBarHeight(false) - 2.0f * kLowFormPadY - kLowFormStatus;
}

DialogParts Shell::BuildLowForm(const std::string& title, Ptr left, Ptr right, Ptr status, Ptr progress,
                                std::vector<Ptr> actions)
{
    const float column = LowFormColumn();
    auto columns =
        Row({FixedWidth(column, std::move(left)), HGap(kLowFormGap), FixedWidth(column, std::move(right)), Stretch()});
    // What it says is under the scrolling, so that a failure is seen from anywhere in the form.
    return {.title = title,
            .body = Col({Stretch(VScroll(std::move(columns)), 1.0),
                         FixedHeight(kLowFormStatus, Row({Stretch(std::move(status)), HGap(8), std::move(progress)}))}),
            .actions = std::move(actions),
            .width = 540.0f,
            .height = 510.0f,
            .padY = kLowFormPadY,
            .stretch = true};
}

// ── Create / Edit Pack (toneSharingPanel/packEditor.ts & folderPack.ts) ─────────

void Shell::OpenPackFlow(const std::string& packId, const std::string& preCheckItemId)
{
    if (!mSession.Tones().HasSession())
    {
        OpenToneSignIn({true, [this, packId, preCheckItemId] { OpenPackModal(packId, preCheckItemId); }, {}});
        return;
    }

    OpenPackModal(packId, preCheckItemId);
}

void Shell::OpenFolderPackFlow(const std::string& folderId)
{
    if (!mSession.Tones().HasSession())
    {
        OpenToneSignIn({true, [this, folderId] { OpenFolderPackFlow(folderId); }, {}});
        return;
    }

    const auto* folder = guitarfx::uiclient::FindPresetFolder(mState.presetFolders, folderId);

    if (folder == nullptr)
    {
        return;
    }

    std::vector<std::string> presetIds;
    std::set<std::string> seen;
    CollectFolderPresetIds(*folder, presetIds, seen);
    OpenPackModal({}, {}, folder->name, std::move(presetIds));
}

void Shell::OpenPackModal(const std::string& packId, const std::string& preCheckItemId, const std::string& folderName,
                          std::vector<std::string> folderPresetIds)
{
    const bool isFolderPack = !folderName.empty();

    // The same pack, filled in already under another page: back to it, as it was left.
    if (mOverlay && packId == mPackFormId && folderName == mPackFormFolder && preCheckItemId.empty() &&
        RaisePage(kPackPage))
    {
        return;
    }

    mPackFormId = packId;
    mPackFormFolder = folderName;

    struct FolderEntry
    {
        std::string presetId;
        std::string presetName;
        std::optional<guitarfx::Preset> fullPreset;
        std::string itemId;
        bool refresh = false;
        std::string blockedReason;
        bool checked = true;
    };

    struct PackModalState
    {
        bool busy = false;
        bool closed = false;
        std::weak_ptr<el::element> layer; // the dialog
        bool isFolderPack = false;
        std::string editingPackId;
        std::string preCheckItemId;
        std::vector<tones::Tone> myItems;
        std::set<std::string> checkedItemIds;
        std::vector<FolderEntry> folderEntries;
        std::string imageFileName;
        std::string imageMimeType;
        std::string imageBytes;
    };

    auto st = std::make_shared<PackModalState>();
    st->isFolderPack = isFolderPack;
    st->editingPackId = packId;
    st->preCheckItemId = preCheckItemId;
    st->myItems = mToneMine;

    if (!preCheckItemId.empty())
    {
        st->checkedItemIds.insert(preCheckItemId);
    }

    const auto label = [this](const char* text) {
        auto l = std::make_shared<Text>(mTheme, text, 11.5f, Weight::Medium);
        l->Colour(mTheme.ModalTextSecondary());
        return FixedHeight(20, l);
    };

    auto [titleEl, titleBox] = TextField(Tr("app.modernMetalEssentials"), Font(Weight::Regular));

    if (isFolderPack)
    {
        titleBox->set_text(folderName);
    }

    auto descBox = el::share(el::basic_text_box("", Font(Weight::Regular)));
    auto descFace = Rounded(mTheme.Tertiary(), 3.0f,
                            VScroll(el::share(el::margin(el::rect{10.0f, 8.0f, 10.0f, 8.0f}, el::hold(descBox)))));

    auto imageLabel = std::make_shared<Text>(mTheme, Tr("toneSharing.noImageSelected"), 11.0f);
    imageLabel->Colour(mTheme.TextMuted());
    auto chooseImageBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    chooseImageBtn->Size(112, 26).Label(Tr("common.chooseImage"), 11.0f);
    auto clearImageBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    clearImageBtn->Size(56, 26).Label(Tr("common.clear"), 11.0f).Disabled(true);

    chooseImageBtn->onClick = [this, alive = std::weak_ptr<bool>(mAlive), st, imageLabel,
                               weakClear = std::weak_ptr<IconButton>(clearImageBtn)] {
        if (st->busy)
        {
            return;
        }

        mSession.Client().RequestBrowsePackImage(
            [this, alive, st, imageLabel, weakClear](std::string fileName, std::string mimeType, std::string bytes,
                                                     std::string err) {
                if (!alive.lock())
                {
                    return;
                }

                if (!err.empty())
                {
                    ShowToast(Tr("toneSharing.imageError"), err, true);
                    return;
                }

                if (bytes.empty())
                {
                    return;
                }

                st->imageFileName = std::move(fileName);
                st->imageMimeType = std::move(mimeType);
                st->imageBytes = std::move(bytes);
                imageLabel->Set(st->imageFileName);
                imageLabel->Colour(mTheme.ModalText());

                if (const auto c = weakClear.lock())
                {
                    c->Disabled(false);
                }

                mSession.View().refresh();
            });
    };

    clearImageBtn->onClick = [this, st, imageLabel, weakClear = std::weak_ptr<IconButton>(clearImageBtn)] {
        if (st->busy)
        {
            return;
        }

        st->imageFileName.clear();
        st->imageMimeType.clear();
        st->imageBytes.clear();
        imageLabel->Set(Tr("toneSharing.noImageSelected"));
        imageLabel->Colour(mTheme.TextMuted());

        if (const auto c = weakClear.lock())
        {
            c->Disabled(true);
        }

        mSession.View().refresh();
    };

    auto itemsHeading =
        std::make_shared<Text>(mTheme,
                               isFolderPack ? (Tr("toneSharing.presetsIn", {{"folderName", folderName}}))
                                            : std::string(Tr("toneSharing.myPublishedPresets")),
                               11.5f, Weight::SemiBold);
    itemsHeading->Colour(mTheme.ModalText());
    auto itemsHint = std::make_shared<Text>(
        mTheme, isFolderPack ? Tr("toneSharing.presetsNotYetOnTone") : Tr("toneSharing.checkPresetsToIncludeIn"),
        11.0f);
    itemsHint->Colour(mTheme.TextMuted());

    auto listSlot = std::make_shared<Slot>(std::make_shared<NoHit>());
    auto statusText = std::make_shared<Text>(mTheme, Tr("common.loading2"), 11.5f);
    statusText->Colour(mTheme.ModalTextSecondary());
    auto progressText = std::make_shared<Text>(mTheme, "", 11.5f);
    progressText->Colour(mTheme.Accent());

    auto cancelBtn = DialogButton(Tr("common.cancel"), {}, false);
    auto saveDraftBtn = DialogButton(Tr("common.saveDraft"), {}, false);
    auto publishBtn = DialogButton(Tr("common.publishPack"), {}, true);

    auto rebuildList = [this, st, listSlot]() {
        std::vector<Ptr> rows;

        if (st->isFolderPack)
        {
            if (st->folderEntries.empty())
            {
                auto empty = std::make_shared<Text>(mTheme, Tr("toneSharing.thisFolderHasNoPresets"), 11.5f);
                empty->Colour(mTheme.TextMuted());
                rows.push_back(FixedHeight(26, empty));
            }
            else
            {
                for (std::size_t i = 0; i < st->folderEntries.size(); ++i)
                {
                    const auto& entry = st->folderEntries[i];
                    const bool blocked = !entry.blockedReason.empty();
                    const std::string hint =
                        blocked ? entry.blockedReason
                                : (entry.refresh ? Tr("toneSharing.updatesOnToneSharing")
                                                 : (!entry.itemId.empty() ? Tr("toneSharing.onToneSharing")
                                                                          : Tr("toneSharing.uploadsAsADraft")));
                    auto cb = std::make_shared<CheckBox>(mTheme, entry.presetName, 11.5f);
                    cb->Set(!blocked && entry.checked);
                    cb->Enabled(!blocked && !st->busy);
                    cb->onClick = [this, st, i, weakCb = std::weak_ptr<CheckBox>(cb)] {
                        if (st->busy || i >= st->folderEntries.size() || !st->folderEntries[i].blockedReason.empty())
                        {
                            return;
                        }

                        st->folderEntries[i].checked = !st->folderEntries[i].checked;

                        if (const auto box = weakCb.lock())
                        {
                            box->Set(st->folderEntries[i].checked);
                        }

                        mSession.View().refresh();
                    };
                    auto hintEl = std::make_shared<Text>(mTheme, hint, 11.0f);
                    hintEl->Colour(mTheme.TextMuted());
                    rows.push_back(FixedHeight(26, Row({cb, Stretch(), Middle(hintEl)})));
                }
            }
        }
        else
        {
            if (st->myItems.empty())
            {
                auto empty = std::make_shared<Text>(mTheme, Tr("toneSharing.noPublishedPresetsYetPublish"), 11.5f);
                empty->Colour(mTheme.TextMuted());
                rows.push_back(FixedHeight(26, empty));
            }
            else
            {
                for (const auto& item : st->myItems)
                {
                    auto cb = std::make_shared<CheckBox>(mTheme, item.title.empty() ? item.id : item.title, 11.5f);
                    cb->Set(st->checkedItemIds.count(item.id) > 0);
                    cb->Enabled(!st->busy);
                    cb->onClick = [this, st, id = item.id, weakCb = std::weak_ptr<CheckBox>(cb)] {
                        if (st->busy)
                        {
                            return;
                        }

                        const bool nowChecked = st->checkedItemIds.count(id) == 0;

                        if (nowChecked)
                        {
                            st->checkedItemIds.insert(id);
                        }
                        else
                        {
                            st->checkedItemIds.erase(id);
                        }

                        if (const auto box = weakCb.lock())
                        {
                            box->Set(nowChecked);
                        }

                        mSession.View().refresh();
                    };
                    rows.push_back(FixedHeight(26, Row({cb, Stretch()})));
                }
            }
        }

        Fill(*listSlot, Pad(8, 6, 8, 6, Col(std::move(rows))));
        mSession.View().layout();
        mSession.View().refresh();
    };

    auto setBusy = [this, st, weakCancel = std::weak_ptr<Button>(cancelBtn),
                    weakDraft = std::weak_ptr<Button>(saveDraftBtn), weakPub = std::weak_ptr<Button>(publishBtn),
                    weakImg = std::weak_ptr<IconButton>(chooseImageBtn),
                    weakClr = std::weak_ptr<IconButton>(clearImageBtn), progressText,
                    rebuildList](bool busy, const std::string& msg) {
        st->busy = busy;

        if (const auto b = weakCancel.lock())
        {
            b->Enabled(!busy);
        }

        if (const auto b = weakDraft.lock())
        {
            b->Enabled(!busy);
        }

        if (const auto b = weakPub.lock())
        {
            b->Enabled(!busy);
        }

        if (const auto b = weakImg.lock())
        {
            b->Disabled(busy);
        }

        if (const auto b = weakClr.lock())
        {
            b->Disabled(busy || st->imageBytes.empty());
        }

        progressText->Set(busy ? msg : std::string{});
        rebuildList();
    };

    cancelBtn->OnClick([this, st] {
        if (!st->busy)
        {
            st->closed = true;
            DismissOverlay();
        }
    });

    // Save Draft / Publish Pack handler.
    auto doSave = [this, alive = std::weak_ptr<bool>(mAlive), st,
                   weakTitle = std::weak_ptr<el::basic_input_box>(titleBox),
                   weakDesc = std::weak_ptr<el::basic_text_box>(descBox), statusText, setBusy](bool publish) {
        if (st->busy)
        {
            return;
        }

        if (!mSession.Tones().HasSession())
        {
            statusText->Set(Tr("toneSharing.signInFirst"));
            mSession.View().refresh();
            return;
        }

        std::string title;

        if (const auto tb = weakTitle.lock())
        {
            title = Trimmed(tb->get_utf8());
        }

        if (title.empty())
        {
            statusText->Set(Tr("toneSharing.packTitleIsRequired"));
            mSession.View().refresh();
            return;
        }

        std::string description;

        if (const auto db = weakDesc.lock())
        {
            description = Trimmed(db->get_utf8());
        }

        std::size_t selectedCount = 0;
        std::size_t uploadCount = 0;

        if (st->isFolderPack)
        {
            for (const auto& entry : st->folderEntries)
            {
                if (entry.blockedReason.empty() && entry.checked)
                {
                    ++selectedCount;

                    if (entry.itemId.empty() || entry.refresh)
                    {
                        ++uploadCount;
                    }
                }
            }
        }
        else
        {
            selectedCount = st->checkedItemIds.size();
        }

        if (selectedCount == 0)
        {
            statusText->Set(Tr("toneSharing.selectAtLeastOnePreset"));
            mSession.View().refresh();
            return;
        }

        // Validate all pending folder-pack presets before uploading anything.
        if (st->isFolderPack && uploadCount > 0)
        {
            for (const auto& entry : st->folderEntries)
            {
                if (!entry.blockedReason.empty() || !entry.checked || (!entry.itemId.empty() && !entry.refresh))
                {
                    continue;
                }

                if (!entry.fullPreset || !tones::HasPublishableSignalChain(*entry.fullPreset))
                {
                    statusText->Set(Tr("toneSharing.hasNoEffectsInIts", {{"preset", entry.presetName}}));
                    mSession.View().refresh();
                    return;
                }

                if (const auto problem =
                        tones::SummarizeSignalChainIssues(tones::ValidatePresetSignalChain(*entry.fullPreset, mState));
                    !problem.empty())
                {
                    statusText->Set(Tr("toneSharing.cantBePublishedFixIt",
                                       {{"preset", entry.presetName}, {"chainProblem", problem}}));
                    mSession.View().refresh();
                    return;
                }
            }
        }

        const bool initialUpdatingPack = !st->editingPackId.empty();
        setBusy(true, publish ? (initialUpdatingPack ? Tr("toneSharing.submittingPackForApproval")
                                                     : Tr("toneSharing.publishingPack"))
                              : Tr("toneSharing.savingPack"));
        statusText->Set(initialUpdatingPack ? Tr("common.saving") : Tr("toneSharing.creatingPack"));
        mSession.View().refresh();

        auto executeSave = [this, alive, st, title, description, publish, statusText, setBusy]() {
            if (!alive.lock() || st->closed)
            {
                return;
            }

            const bool updatingPack = !st->editingPackId.empty();
            setBusy(true, publish ? (updatingPack ? Tr("toneSharing.submittingPackForApproval")
                                                  : Tr("toneSharing.publishingPack"))
                                  : Tr("toneSharing.savingPack"));
            statusText->Set(updatingPack ? Tr("common.saving") : Tr("toneSharing.creatingPack"));
            mSession.View().refresh();

            auto finishWithItemIds = [this, alive, st, title, description, publish, updatingPack, statusText,
                                      setBusy](std::vector<std::string> itemIds) {
                if (!alive.lock() || st->closed)
                {
                    return;
                }

                std::set<std::string> draftSet;

                for (const auto& item : st->myItems)
                {
                    if (item.moderationStatus == "draft")
                    {
                        draftSet.insert(item.id);
                    }
                }

                std::vector<std::string> draftIds;

                for (const auto& id : itemIds)
                {
                    if (draftSet.count(id) > 0)
                    {
                        draftIds.push_back(id);
                    }
                }

                ToneService::PackSaveRequest req;
                req.editingPackId = st->editingPackId;
                req.title = title;
                req.description = description;
                req.itemIds = std::move(itemIds);
                req.draftItemIds = std::move(draftIds);
                req.thumbnailMimeType = st->imageMimeType;
                req.thumbnailBytes = st->imageBytes;
                req.publish = publish;

                mSession.Tones().SavePack(req, [this, alive, st, publish, updatingPack, statusText,
                                                setBusy](const ToneService::PackSaveResult& res) {
                    if (!alive.lock() || st->closed)
                    {
                        return;
                    }

                    if (!res.ok)
                    {
                        if (!res.conflictPackId.empty())
                        {
                            st->editingPackId = res.conflictPackId;
                        }

                        setBusy(false, {});

                        statusText->Set(
                            Tr("toneSharing.failed",
                               {{"publish", std::string(publish ? Tr("common.publish") : Tr("common.save"))},
                                {"error", res.error},
                                {"publish2",
                                 (!res.conflictPackId.empty()
                                      ? (Tr("toneSharing.pressAgainToUpdateIt2",
                                            {{"publish", (publish ? Tr("common.publish") : Tr("common.save"))}}))
                                      : std::string{})}}));
                        mSession.View().refresh();
                        return;
                    }

                    st->editingPackId = res.packId;
                    setBusy(false, {});

                    if (publish)
                    {
                        const std::string outcome = updatingPack
                                                        ? (res.live ? Tr("toneSharing.publishedPackUpdated")
                                                                    : Tr("toneSharing.packUpdatedAndSubmittedFor"))
                                                        : (res.live ? Tr("toneSharing.packPublished")
                                                                    : Tr("toneSharing.packSubmittedForReviewIt"));
                        CloseOverlayLayer(st->layer);
                        ShowToast(outcome, {}, false);
                    }
                    else
                    {
                        statusText->Set(Tr("toneSharing.draftSaved"));
                        mSession.View().refresh();
                    }

                    LoadTones(false);
                    Mark(kPage);
                });
            };

            if (!st->isFolderPack)
            {
                std::vector<std::string> ids;

                for (const auto& item : st->myItems)
                {
                    if (st->checkedItemIds.count(item.id) > 0)
                    {
                        ids.push_back(item.id);
                    }
                }

                finishWithItemIds(std::move(ids));
                return;
            }

            // Upload checked folder presets that need creating or refreshing, sequentially.
            auto pendingIdx = std::make_shared<std::vector<std::size_t>>();

            for (std::size_t i = 0; i < st->folderEntries.size(); ++i)
            {
                const auto& e = st->folderEntries[i];

                if (e.blockedReason.empty() && e.checked && (e.itemId.empty() || e.refresh))
                {
                    pendingIdx->push_back(i);
                }
            }

            auto pos = std::make_shared<std::size_t>(0);
            auto step = std::make_shared<std::function<void()>>();
            *step = [this, alive, st, pendingIdx, pos, step, publish, statusText, setBusy, finishWithItemIds]() {
                if (!alive.lock() || st->closed)
                {
                    *step = nullptr;
                    return;
                }

                if (*pos >= pendingIdx->size())
                {
                    std::vector<std::string> ids;

                    for (const auto& e : st->folderEntries)
                    {
                        if (e.blockedReason.empty() && e.checked && !e.itemId.empty())
                        {
                            ids.push_back(e.itemId);
                        }
                    }

                    auto finish = finishWithItemIds;
                    *step = nullptr;
                    finish(std::move(ids));
                    return;
                }

                const std::size_t entryIndex = (*pendingIdx)[(*pos)++];
                auto& entry = st->folderEntries[entryIndex];
                statusText->Set(Tr("toneSharing.presetOf",
                                   {{"itemId", std::string(entry.itemId.empty() ? Tr("toneSharing.uploading")
                                                                                : Tr("toneSharing.updating"))},
                                    {"uploaded", *pos},
                                    {"count", pendingIdx->size()},
                                    {"preset", entry.presetName}}));
                mSession.View().refresh();

                ToneService::PresetPublishMeta meta;
                meta.title = entry.presetName;

                if (entry.fullPreset)
                {
                    meta.description = entry.fullPreset->description;
                    meta.tags = entry.fullPreset->tags;
                }

                auto onUploaded = [this, alive, st, entryIndex, step, publish, statusText,
                                   setBusy](const std::optional<tones::Tone>& item, const std::string& err) {
                    if (!alive.lock() || st->closed)
                    {
                        *step = nullptr;
                        return;
                    }

                    if (!err.empty() || !item)
                    {
                        *step = nullptr;
                        setBusy(false, {});

                        statusText->Set(
                            Tr("common.failed",
                               {{"action", std::string(publish ? Tr("common.publish") : Tr("common.save"))},
                                {"message", (err.empty() ? std::string(Tr("toneSharing.presetUploadFailed")) : err)}}));
                        mSession.View().refresh();
                        return;
                    }

                    st->folderEntries[entryIndex].itemId = item->id;
                    st->folderEntries[entryIndex].refresh = false;
                    tones::Tone stored = *item;

                    if (stored.moderationStatus.empty())
                    {
                        stored.moderationStatus = "draft";
                    }

                    std::erase_if(st->myItems, [&](const tones::Tone& t) { return t.id == stored.id; });
                    st->myItems.push_back(std::move(stored));
                    (*step)();
                };

                if (!entry.itemId.empty())
                {
                    mSession.Tones().UpdatePresetItem(entry.itemId, entry.presetId, meta, onUploaded);
                }
                else
                {
                    mSession.Tones().CreatePresetItem(entry.presetId, meta,
                                                      [onUploaded](const std::optional<tones::Tone>& item, bool,
                                                                   const std::string& err) { onUploaded(item, err); });
                }
            };
            (*step)();
        };

        auto afterTitleCheck = [this, alive, st, uploadCount, publish, statusText, setBusy, executeSave]() {
            if (!alive.lock() || st->closed)
            {
                return;
            }

            if (uploadCount > 0)
            {
                EnsurePublishConsent(executeSave, [this, alive, st, publish, statusText,
                                                   setBusy](const std::string& reason) {
                    if (!alive.lock() || st->closed)
                    {
                        return;
                    }

                    setBusy(false, {});
                    statusText->Set(Tr("toneSharing.cancelled",
                                       {{"publish", std::string(publish ? Tr("common.publish") : Tr("common.save"))},
                                        {"message", reason}}));
                    mSession.View().refresh();
                });
            }
            else
            {
                executeSave();
            }
        };

        if (st->editingPackId.empty())
        {
            mSession.Tones().Get(tones::kMyPacksPath, [this, alive, st, title, statusText, setBusy,
                                                       afterTitleCheck](const tones::Response& r) {
                if (!alive.lock() || st->closed)
                {
                    return;
                }

                if (!r.ok)
                {
                    setBusy(false, {});
                    statusText->Set(Tr("toneSharing.couldNotCheckYourPacks", {{"message", r.error}}));
                    mSession.View().refresh();
                    return;
                }

                const auto packs = tones::ParsePacks(r.data);

                if (const auto same = tones::FindPackByTitle(title, packs))
                {
                    const float width = 460.0f;
                    const std::string detail = Tr("toneSharing.youAlreadyHaveAPack", {{"title", same->title}});
                    auto body = std::make_shared<Paragraph>(mTheme, detail, width - 40.0f, metrics::kTextSize);
                    body->Colour(mTheme.ModalTextSecondary());
                    auto cancelConflict = [this, alive, st, statusText, setBusy] {
                        DismissOverlay();

                        if (alive.lock() && !st->closed)
                        {
                            setBusy(false, {});
                            statusText->Set(Tr("toneSharing.notSaved"));
                            mSession.View().refresh();
                        }
                    };
                    mNextOverlayInterrupts = true;
                    ShowDialog({.title = Tr("toneSharing.updatePack"),
                                .body = Col({body, Stretch()}),
                                .actions = {DialogButton(Tr("common.cancel"), cancelConflict, false),
                                            DialogButton(
                                                Tr("common.update"),
                                                [this, alive, st, id = same->id, afterTitleCheck] {
                                                    DismissOverlay();

                                                    if (alive.lock() && !st->closed)
                                                    {
                                                        st->editingPackId = id;
                                                        afterTitleCheck();
                                                    }
                                                },
                                                true)},
                                .width = width,
                                .height = 250.0f,
                                .onClose = cancelConflict,
                                .description = detail});
                    return;
                }

                afterTitleCheck();
            });
        }
        else
        {
            afterTitleCheck();
        }
    };

    saveDraftBtn->OnClick([doSave] { doSave(false); });
    publishBtn->OnClick([doSave] { doSave(true); });

    // Load initial data (myItems, pack details if editing, or folder presets if folder pack).
    mSession.Tones().Get(tones::kMyItemsPath, [this, alive = std::weak_ptr<bool>(mAlive), st, packId,
                                               folderPresetIds = std::move(folderPresetIds),
                                               weakTitle = std::weak_ptr<el::basic_input_box>(titleBox),
                                               weakDesc = std::weak_ptr<el::basic_text_box>(descBox), statusText,
                                               rebuildList](const tones::Response& r) {
        if (!alive.lock() || st->closed)
        {
            return;
        }

        if (r.ok)
        {
            st->myItems = tones::ParseItems(r.data);
            mToneMine = st->myItems;
        }
        else
        {
            statusText->Set(Tr("common.loadFailed", {{"message", r.error}}));
            mSession.View().refresh();
            return;
        }

        if (st->isFolderPack)
        {
            std::set<std::string> ownIds;

            for (const auto& item : st->myItems)
            {
                ownIds.insert(item.id);
            }

            st->folderEntries.clear();

            for (const auto& pid : folderPresetIds)
            {
                FolderEntry entry;
                entry.presetId = pid;
                entry.presetName = pid;

                if (const auto* summary = mState.FindPresetSummary(pid); summary && !summary->name.empty())
                {
                    entry.presetName = summary->name;
                }

                const std::string originItemId = tones::ItemIdForPreset(mState.appSettings, pid);

                if (!originItemId.empty())
                {
                    if (ownIds.count(originItemId) > 0)
                    {
                        entry.itemId = originItemId;
                        entry.refresh = false;
                    }
                    else
                    {
                        entry.blockedReason = Tr("toneSharing.fromToneSharing");
                        entry.checked = false;
                    }
                }
                else if (const auto match =
                             tones::FindPublishedItemForPreset(pid, entry.presetName, st->myItems, false))
                {
                    entry.itemId = match->item.id;
                    entry.refresh = true;
                }

                st->folderEntries.push_back(std::move(entry));
            }

            // Fetch full presets so chain validation and description/tags are ready before upload.
            if (st->folderEntries.empty())
            {
                statusText->Set("");
                rebuildList();
                return;
            }

            auto remaining = std::make_shared<std::size_t>(st->folderEntries.size());

            for (std::size_t i = 0; i < st->folderEntries.size(); ++i)
            {
                const std::string pid = st->folderEntries[i].presetId;
                mSession.Client().RequestPresetById(
                    pid, [this, alive, st, i, remaining, statusText, rebuildList](std::optional<guitarfx::Preset> p) {
                        if (!alive.lock() || st->closed)
                        {
                            return;
                        }

                        if (p && i < st->folderEntries.size())
                        {
                            if (!p->name.empty())
                            {
                                st->folderEntries[i].presetName = p->name;
                            }

                            st->folderEntries[i].fullPreset = std::move(p);
                        }

                        if (--(*remaining) == 0)
                        {
                            statusText->Set("");
                            rebuildList();
                        }
                    });
            }

            return;
        }

        if (!packId.empty())
        {
            mSession.Tones().Get(tones::PackPath(packId), [this, alive, st, weakTitle, weakDesc, statusText,
                                                           rebuildList](const tones::Response& pr) {
                if (!alive.lock() || st->closed)
                {
                    return;
                }

                if (!pr.ok)
                {
                    statusText->Set(Tr("common.loadFailed", {{"message", pr.error}}));
                    rebuildList();
                    return;
                }

                if (const auto detail = tones::ParsePackDetail(pr.data))
                {
                    if (const auto tb = weakTitle.lock())
                    {
                        tb->set_text(detail->pack.title);
                    }

                    if (const auto db = weakDesc.lock())
                    {
                        db->set_text(detail->pack.description);
                    }

                    st->checkedItemIds.clear();

                    for (const auto& entry : detail->items)
                    {
                        st->checkedItemIds.insert(entry.itemId);
                    }

                    if (!st->preCheckItemId.empty())
                    {
                        st->checkedItemIds.insert(st->preCheckItemId);
                    }
                }

                statusText->Set("");
                rebuildList();
            });
        }
        else
        {
            statusText->Set("");
            rebuildList();
        }
    });

    const Ptr listFace = Over(VScroll(listSlot), el::share(Surface(mTheme.Input(), mTheme.Border(), 6.0f)));
    const std::string modalTitle = isFolderPack ? Tr("toneSharing.createPackFromFolder")
                                                : (!packId.empty() ? Tr("common.editPack") : Tr("common.createPack"));

    // A page too low for one column has two: what is written, and the presets.
    const auto parts =
        [this, modalTitle, cancelBtn, saveDraftBtn, publishBtn, listFace, descFace, statusText, progressText,
         itemsHeading, itemsHint, titleRow = Ptr(FixedHeight(34, titleEl)), titleLabel = label(Tr("common.packTitle")),
         descLabel = label(Tr("common.description")), imageHeading = label(Tr("app.packImageOptional")),
         imageRow = Ptr(FixedHeight(26, Row({chooseImageBtn, HGap(8), Middle(imageLabel), Stretch(), clearImageBtn}))),
         lowImageRow = Ptr(FixedHeight(26, Row({chooseImageBtn, HGap(8), Stretch(Middle(imageLabel)), HGap(8),
                                                clearImageBtn})))]() -> DialogParts {
        const bool low = LowPage();
        progressText->Hug(low);
        itemsHeading->Hug(low);
        itemsHint->Alignment(low ? HAlign::Right : HAlign::Left);

        if (low)
        {
            const float height = LowFormHeight();
            // Said in full or not at all.
            const float hintRoom =
                LowFormColumn() - 10.0f - MeasureTextWidth(itemsHeading->Value(), Font(Weight::SemiBold).size(11.5f));
            const bool hinted = MeasureTextWidth(itemsHint->Value(), Font(Weight::Regular).size(11.0f)) <= hintRoom;
            return BuildLowForm(
                modalTitle,
                Col({titleLabel, titleRow, VGap(4), descLabel,
                     FixedHeight(std::max(40.0f, height - 20.0f - 34.0f - 4.0f - 20.0f - 4.0f - 26.0f), descFace),
                     VGap(4), lowImageRow}),
                Col({FixedHeight(20,
                                 Row({Middle(itemsHeading), HGap(8), hinted ? Stretch(Middle(itemsHint)) : Stretch()})),
                     FixedHeight(std::max(88.0f, height - 20.0f), listFace), Stretch()}),
                statusText, progressText, {cancelBtn, saveDraftBtn, publishBtn});
        }

        std::vector<Ptr> rows{
            titleLabel,
            titleRow,
            VGap(8),
            descLabel,
            FixedHeight(56, descFace),
            VGap(8),
            imageHeading,
            imageRow,
            VGap(10),
            FixedHeight(20, Row({Middle(itemsHeading), Stretch(), Middle(itemsHint)})),
            VGap(4),
            FixedHeight(150, listFace),
            VGap(8),
            FixedHeight(20, statusText),
            FixedHeight(18, progressText),
        };
        return {.title = modalTitle,
                .body = Col(std::move(rows)),
                .actions = {cancelBtn, saveDraftBtn, publishBtn},
                .width = 560.0f,
                .height = 540.0f};
    };

    ShowPageDialog(kPackPage, parts);
    NameOverlay(modalTitle, {});
    mOverlayCancel = [this, st] {
        if (!st->busy)
        {
            st->closed = true;
            DismissOverlay();
        }
    };
    st->layer = mOverlay;
    mOnOverlayClosed = [st] { st->closed = true; };
}
} // namespace nanoq::ui
