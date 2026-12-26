// The preset details dialog: naming, describing and tagging the active preset, or a new one.

#include "config/AppConfig.generated.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/FrameParts.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/TextArea.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/PresetInspect.h"
#include "uiclient/ToneSharing.h"

#include <algorithm>
#include <cctype>
#include <set>
#include <utility>

namespace nanoq::ui
{
void Shell::EditActivePreset()
{
    if (mState.activePreset && guitarfx::uiclient::CanModifyActivePreset(mState))
    {
        // One never saved has no stored details to change: it is saved, with its sound.
        OpenPresetDetails(mState.FindPresetSummary(mState.activePresetId) == nullptr);
    }
}

void Shell::OpenPresetDetails(bool asNew)
{
    // The web UI's save dialog (save-preset-modal.html): a name, a folder, tags and a description.
    // Saving as new names the copy; otherwise it saves these details of the preset playing, and its
    // sound stays as it is. The input peak it was designed at and its JSON with Validate and Clean Up
    // (presets/inspectModal.ts) are for debugging, behind that feature flag.
    if (!mState.activePreset)
    {
        return;
    }

    using guitarfx::uiclient::PresetFolder;
    const auto& preset = *mState.activePreset;

    struct DetailsState
    {
        std::vector<std::string> tags;
        std::string folderId; // "" for none
        std::optional<double> stagedPeak;
        std::optional<nlohmann::json> cleaned;
        nlohmann::json json;
        guitarfx::uiclient::PeakHold hold;
    };

    auto st = std::make_shared<DetailsState>();
    st->tags = preset.tags;
    st->json = guitarfx::uiclient::InspectablePresetJson(preset);

    const auto choices = [this, asNew] {
        return guitarfx::uiclient::ChooseSaveFolder(
            mState.presetFolders, asNew ? std::string() : mState.activePresetId,
            frame::StringSetting(mState.appSettings, guitarfx::settings::kPresetsLastSaveFolderId, ""));
    };
    st->folderId = choices().selected;

    // Only a preset stored in the user's library has details of its own to save. One of an archive
    // session is saved whole.
    const auto* summary = mState.FindPresetSummary(mState.activePresetId);
    const bool detailsOnly = !asNew && summary != nullptr && summary->source == "user";
    const bool tools =
        !detailsOnly && guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::DebugStateCapture);
    std::string startName = preset.name;

    if (asNew)
    {
        std::vector<std::string> taken;

        for (const auto& p : mState.presetList)
        {
            taken.push_back(p.name);
        }

        startName = guitarfx::uiclient::SuggestPresetCopyName(preset.name, taken);
    }

    const auto* current = guitarfx::uiclient::FindPresetFolder(mState.presetFolders, st->folderId);

    const auto field = [](const char* placeholder, const std::string& text) {
        auto made = TextField(placeholder, Font(Weight::Regular).size(metrics::kSmallText));
        made.second->set_text(text);
        return made;
    };
    auto [nameElement, nameBox] = field(Tr("presets.myCustomPreset"), startName);
    nameBox->select_all(); // typing replaces it
    // The description is three rows (a textarea, rows=3), and Enter starts a new line in it.
    auto descriptionBox = std::make_shared<TextArea>(
        preset.description, Font(Weight::Regular).size(metrics::kSmallText), Tr("common.optionalDescription"));
    auto descriptionElement =
        VScroll(el::share(el::margin(el::rect{10.0f, 8.0f, 10.0f, 8.0f}, el::hold(descriptionBox))));

    // A form label (.form-group label): small, bold, in capitals.
    const auto label = [this](const std::string& text) {
        auto t = std::make_shared<Text>(mTheme, Upper(text), 11.0f, Weight::SemiBold);
        t->AccessHeading(3); // a section title, to a screen reader
        t->Colour(mTheme.ModalText());
        return FixedHeight(22, Middle(t));
    };

    // ── The folder ──
    auto folder = std::make_shared<PickerField>(mTheme, mIcons);
    folder->AccessName(Tr("common.folder"));
    folder->Set(current != nullptr ? current->name : std::string(Tr("common.noFolder")));
    folder->onClick = [this, st, choices, weak = std::weak_ptr<PickerField>(folder)] {
        const auto picker = weak.lock();

        if (!picker)
        {
            return;
        }

        const auto choose = [this, st, weak](const std::string& id, const std::string& name) {
            st->folderId = id;

            if (const auto p = weak.lock())
            {
                p->Set(name);
                mSession.Repaint(*p);
            }
        };
        std::vector<MenuItem> items{
            {Tr("common.noFolder"), st->folderId.empty(), false, [choose] { choose({}, Tr("common.noFolder")); }}};

        for (const auto& [f, depth] : choices().folders)
        {
            items.push_back({std::string(static_cast<std::size_t>(depth) * 2, ' ') + f->name, f->id == st->folderId,
                             false, [choose, id = f->id, name = f->name] { choose(id, name); }});
        }

        OpenDropdown(picker->Bounds(), std::move(items), std::max(260.0f, picker->Bounds().width()));
    };

    // ── Tags: the standard ones, and any others the preset already has ──
    auto tagSlot = MakeSlot();
    auto fillTags = std::make_shared<std::function<void()>>();
    std::weak_ptr<std::function<void()>> weakFill = fillTags;
    *fillTags = [this, st, tagSlot, weakFill] {
        auto all = guitarfx::uiclient::tones::StandardTags();

        for (const auto& t : st->tags)
        {
            if (std::find(all.begin(), all.end(), t) == all.end())
            {
                all.push_back(t);
            }
        }

        std::sort(all.begin(), all.end(), [](const std::string& a, const std::string& b) {
            const auto la = Lower(a);
            const auto lb = Lower(b);
            return la != lb ? la < lb : a < b;
        });

        std::vector<Ptr> rows, row;
        float used = 0.0f;

        for (const auto& tag : all)
        {
            const bool on = std::find(st->tags.begin(), st->tags.end(), tag) != st->tags.end();
            auto chip = std::make_shared<Button>(
                mTheme, tag,
                [this, st, tag, on, weakFill] {
                    if (on)
                    {
                        st->tags.erase(std::remove(st->tags.begin(), st->tags.end(), tag), st->tags.end());
                    }
                    else
                    {
                        st->tags.push_back(tag);
                    }

                    mSession.View().post([alive = std::weak_ptr<bool>(mAlive), weakFill] {
                        if (const auto fill = weakFill.lock(); fill && alive.lock())
                        {
                            (*fill)();
                        }
                    });
                },
                Button::Style::Flat);
            chip->Selected(on).TextSize(metrics::kSmallText);
            const float w = MeasureTextWidth(tag, Font(Weight::Medium).size(metrics::kSmallText)) + 26.0f;

            if (used + w > 500.0f && !row.empty())
            {
                row.push_back(Stretch());
                rows.push_back(FixedHeight(30, Row(row)));
                row.clear();
                used = 0.0f;
            }

            row.push_back(chip);
            row.push_back(HGap(4));
            used += w + 4.0f;
        }

        if (!row.empty())
        {
            row.push_back(Stretch());
            rows.push_back(FixedHeight(30, Row(row)));
        }

        Fill(*tagSlot, Col(rows));
        mSession.View().layout();
        mSession.View().refresh();
    };
    (*fillTags)();
    mDetailsTags = fillTags; // kept while the dialog is open: the chips hold it only weakly

    // ── Input Peak Level: the raw input's peak over ten seconds, and the one the preset keeps ──
    using guitarfx::uiclient::FormatPeakDb;
    const auto cell = [this](const std::string& text, bool value) {
        auto t = std::make_shared<Text>(mTheme, text, metrics::kSmallText, value ? Weight::SemiBold : Weight::Medium);
        t->Colour(value ? mTheme.ModalText() : mTheme.ModalTextSecondary());

        if (value)
        {
            t->Alignment(HAlign::Right);
        }

        return t;
    };
    auto rawPeak = cell(FormatPeakDb(std::nullopt), true);
    auto designedPeak = cell(FormatPeakDb(preset.designedPeakInputDbfs), true);
    auto apply =
        std::make_shared<Button>(mTheme, Tr("common.applyCurrent"), std::function<void()>{}, Button::Style::Plain);
    apply->TextSize(11.0f).MinWidth(104);
    apply->OnClick([this, st, designedPeak] {
        const auto peak = st->hold.Peak();

        if (!peak)
        {
            ShowToast(Tr("presets.noPeakDataAvailableYet"), "", false);
            return;
        }

        st->stagedPeak = *peak;
        designedPeak->Set(FormatPeakDb(peak));
        mSession.Repaint(*designedPeak);
    });
    auto peakBox = Over(PadXY(14, 8,
                              Col({FixedHeight(26, Row({cell(Tr("presets.rawInputPeak10s"), false), rawPeak})),
                                   FixedHeight(32, Row({cell(Tr("presets.designedPeak"), false), designedPeak, HGap(10),
                                                        Middle(apply)}))})),
                        el::share(Surface(mTheme.ModalRaised(), mTheme.ModalRule(), 8.0f)));

    // On the drop-down's fill, so the two read as one kind of field.
    const auto box = [this](Ptr element) { return FixedHeight(32, Rounded(mTheme.Tertiary(), 3.0f, element)); };
    // ── The JSON, read-only, with Validate and Clean Up ──
    auto code = std::make_shared<CodeBlock>(mTheme);
    code->Set(st->json.dump(2));
    auto report = std::make_shared<CodeBlock>(mTheme);
    auto reportSlot = MakeSlot();
    const auto showReport = [this, report, reportSlot](const std::vector<std::string>& lines) {
        std::string text;

        for (const auto& line : lines)
        {
            text += (text.empty() ? "" : "\n") + line;
        }

        report->Set(text);
        Fill(*reportSlot, Col({report, VGap(10)}));
        mSession.View().layout();
        mSession.View().refresh();
    };
    auto validate = std::make_shared<Button>(
        mTheme, Tr("common.validate"),
        [st, showReport] {
            auto issues = guitarfx::uiclient::ValidatePresetJson(st->cleaned ? *st->cleaned : st->json);
            showReport(issues.empty() ? std::vector<std::string>{Tr("presets.noIssuesFound")} : issues);
        },
        Button::Style::Plain);
    auto cleanUp = std::make_shared<Button>(
        mTheme, Tr("common.cleanUp"),
        [this, st, code, showReport] {
            auto result = guitarfx::uiclient::CleanupPresetJson(st->json);
            code->Set(result.cleaned.dump(2));
            st->cleaned = std::move(result.cleaned);
            showReport(guitarfx::uiclient::CleanupReport(result));
            mSession.View().refresh();
        },
        Button::Style::Plain);
    validate->MinWidth(88);
    cleanUp->MinWidth(88);

    std::vector<Ptr> form{label(Tr("common.name")),
                          box(nameElement),
                          VGap(12),
                          label(Tr("common.folder")),
                          FixedHeight(34, folder),
                          VGap(12),
                          label(Tr("common.tags")),
                          tagSlot,
                          VGap(12),
                          label(Tr("common.description")),
                          FixedHeight(64, Rounded(mTheme.Tertiary(), 3.0f, descriptionElement))};

    if (tools)
    {
        form.insert(form.end(), {VGap(12), label(Tr("presets.inputPeakLevel")), FixedHeight(74, peakBox), VGap(12),
                                 label(Tr("presets.presetJsonReadOnly")),
                                 FixedHeight(34, Row({validate, HGap(8), cleanUp, Stretch()})), VGap(10), reportSlot,
                                 FixedHeight(180, VScroll(code))});
    }

    const auto trim = [](std::string text) {
        const auto first = text.find_first_not_of(" \t");
        const auto last = text.find_last_not_of(" \t");
        return first == std::string::npos ? std::string() : text.substr(first, last - first + 1);
    };
    auto save = [this, st, asNew, detailsOnly, trim, nameBox = nameBox, descriptionBox = descriptionBox] {
        guitarfx::uiclient::UiCommands::PresetDetails details;
        details.name = trim(nameBox->get_utf8());

        if (details.name.empty())
        {
            return;
        }

        // Not shown any more (folders and tags say it better), and kept as it was.
        details.category = mState.activePreset ? mState.activePreset->category : std::string();
        details.description = trim(descriptionBox->get_utf8());
        details.tags = st->tags;
        details.folderId = st->folderId;
        details.designedPeakInputDbfs = st->stagedPeak;
        details.preset = st->cleaned;
        mOnOverlayClosed = nullptr; // saved, so whatever waits for it goes on
        CloseOverlay();

        if (detailsOnly)
        {
            mSession.Commands().UpdatePresetDetails(mState.activePresetId, details);
        }
        else
        {
            mSession.Commands().SavePresetWithDetails(details, asNew);
        }

        mSession.Commands().SetSetting(guitarfx::settings::kPresetsLastSaveFolderId,
                                       guitarfx::uiclient::IsFactoryPresetFolder(st->folderId) ? std::string()
                                                                                               : st->folderId);
    };

    // Enter in the name saves, as a web form's does: with the on-screen keyboard up the footer's
    // Save is under it, and its Enter key is the way to commit.
    nameBox->on_enter = [save](std::string_view) {
        save();
        return true;
    };

    // Cancel, the cross and Esc ask before what was changed goes.
    const auto cancel = [this, st, trim, save, name = startName, folderId = st->folderId, tags = st->tags,
                         description = preset.description, nameBox = nameBox, descriptionBox = descriptionBox] {
        const bool changed = trim(nameBox->get_utf8()) != trim(name) || st->folderId != folderId || st->tags != tags ||
                             descriptionBox->get_utf8() != description;

        if (!changed)
        {
            CloseOverlay();
            return;
        }

        const auto typed = trim(nameBox->get_utf8());
        AskToSave(Tr("presets.saveTheChangesTo", {{"name", typed.empty() ? name : typed}}), save,
                  [this] { CloseOverlay(); });
    };
    auto saveButton = DialogButton(Tr("common.save"), save, true);
    NeedsName(nameBox, saveButton);
    ShowDialog({.title = asNew ? Tr("presets.savePresetAs") : Tr("presets.editDetails"),
                .body = Col(form),
                .actions = {DialogButton(Tr("common.cancel"), cancel, false), saveButton},
                .width = 560.0f,
                .height = 900.0f,
                .fitsBody = true,
                .onClose = cancel});

    // Closed without saving, the player stays where they are (KeepChangesThen).
    mOnOverlayClosed = [this] { mKeptChanges.reset(); };

    if (!tools)
    {
        return;
    }

    // The raw input's peak follows the meters while the dialog is open.
    mInstrumentSubs.push_back(mSession.Client().Subscribe(guitarfx::uiclient::Topic::Telemetry, [this, st, rawPeak] {
        st->hold.Push(mState.telemetry.rawInput.peakDb, UiSession::Now());
        const auto text = FormatPeakDb(st->hold.Peak());

        if (text != rawPeak->Value())
        {
            rawPeak->Set(text);
            mSession.Repaint(*rawPeak);
        }
    }));
}
} // namespace nanoq::ui
