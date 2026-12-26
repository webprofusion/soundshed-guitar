// InputLevelling.cpp - input levelling (the web UI's settings/inputCalibration.ts): the flyout
// under the input meter, with the profiles (choose one, or none; delete one) and Train, and the
// training dialog, which shows the raw input's live and captured peaks and the trim saving
// would apply, and saves a profile under a name. With the Pickup Match feature on, the flyout
// has a second tab, Pickup Match's (PickupMatchTab.cpp).
//
// The engine owns all of it (PluginControllerInputLevelling.cpp): the profiles, the peak hold on
// the raw input and the trim maths. This only draws what it reports and sends commands.

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/TextArea.h"

#include "ui/UiText.h"
#include "uiclient/InputLevelling.h"
#include "uiclient/PickupMatch.h"

#include <algorithm>
#include <memory>

namespace nanoq::ui
{
using guitarfx::uiclient::Topic;

namespace
{
/// The flyout's rows: a name over its note.
constexpr float kLevellingRowHeight = 46.0f;

/// `text` cut to at most `bytes`, on a character's edge (the web's maxlength).
std::string Capped(std::string text, std::size_t bytes)
{
    if (text.size() <= bytes)
    {
        return text;
    }

    std::size_t end = bytes;

    while (end > 0 && (static_cast<unsigned char>(text[end]) & 0xC0) == 0x80)
    {
        --end;
    }

    return text.substr(0, end);
}

/// A training metric (.input-calibration-metric-card): its label in capitals, the figure, and
/// what it is; the captured peak's edged in the accent.
class MetricFace final : public el::element
{
  public:
    MetricFace(const Theme& theme, bool accent) : mTheme(theme), mAccent(accent)
    {
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        cnv.fill_style(mTheme.ModalRaised());
        cnv.fill_round_rect(b, 12.0f);
        cnv.stroke_style(mAccent ? mTheme.Accent().opacity(0.48f) : mTheme.ModalBorder());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 12.0f);

        if (mAccent)
        {
            cnv.stroke_style(mTheme.Accent().opacity(0.18f));
            cnv.stroke_round_rect(b.inset(1.5f, 1.5f), 11.0f);
        }
    }

  private:
    const Theme& mTheme;
    bool mAccent;
};

/// The training row's box (.input-calibration-training-row): raised, tinted a little toward the accent.
class TrainingFace final : public el::element
{
  public:
    explicit TrainingFace(const Theme& theme) : mTheme(theme)
    {
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        cnv.fill_style(mTheme.ModalRaised());
        cnv.fill_round_rect(b, 12.0f);
        cnv.fill_style(mTheme.Accent().opacity(0.12f));
        cnv.fill_round_rect(b, 12.0f);
        cnv.stroke_style(mTheme.ModalBorder());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 12.0f);
    }

  private:
    const Theme& mTheme;
};

std::string Trimmed(std::string text)
{
    const auto first = text.find_first_not_of(" \t\r\n");

    if (first == std::string::npos)
    {
        return {};
    }

    const auto last = text.find_last_not_of(" \t\r\n");
    return text.substr(first, last - first + 1);
}
} // namespace

Ptr Shell::BuildInputLevellingButton()
{
    // The web UI's chevron under the input meter; lit while a profile is applied.
    // 18 x 16, edged in the accent while levelling is applied (.input-vu-meter-dropdown-trigger).
    auto button = std::make_shared<IconButton>(mTheme, mIcons, "ui-chevron-down", IconButton::Look::Pill);
    button->Size(18, 16).IconSize(9).TouchTarget(36).AccessName(Tr("audio.inputLevellingAndPickupMatch"));
    button->onClick = [this, b = button.get()] { OpenInputLevelling(b->Bounds()); };
    mLive.Bind(
        button,
        [this] {
            const auto& levelling = mState.inputLevelling;
            return !levelling.trainingActive && levelling.Active() != nullptr;
        },
        &IconButton::Lit);

    if (!mState.inputLevelling.known)
    {
        mSession.Commands().GetInputLevelling();
    }

    return button;
}

void Shell::OpenInputLevelling(el::rect anchor, bool pickupTab)
{
    if (pickupTab && guitarfx::uiclient::pickup_match::TabShown(mState))
    {
        OpenPickupMatchFlyout(anchor);
        return;
    }

    auto body = MakeSlot();
    auto rebuild = std::make_shared<std::function<void()>>();
    *rebuild = [this, body] {
        const auto& levelling = mState.inputLevelling;
        const auto* active = levelling.trainingActive ? nullptr : levelling.Active();

        auto title = std::make_shared<Text>(mTheme, TrUpper("common.inputLevelling"), 11.0f, Weight::SemiBold);
        title->Colour(mTheme.DarkOr(el::rgba(220, 227, 243, 173), mTheme.TextSecondary()));
        // Only what the ticked row does not say.
        auto subtitle =
            std::make_shared<Text>(mTheme, levelling.trainingActive ? Tr("settings.trainingBypassActive") : "", 11.0f);
        subtitle->Colour(mTheme.TextMuted()).Alignment(Text::Align::Right);

        std::vector<Ptr> rows{FixedHeight(16, Row({title, Stretch(nullptr, 0.001), subtitle})), VGap(6)};
        // Each row is its name over a note, and what it applies at the right (.input-calibration-
        // toolbar-item).
        auto none = std::make_shared<ListRow>(mTheme, Tr("settings.noLevelling"),
                                              active == nullptr ? Tr("settings.active") : Tr("common.offCaps"),
                                              active == nullptr, false, [this] {
                                                  mSession.Commands().SelectInputLevellingProfile("");
                                                  CloseOverlay();
                                              });
        none->Note(Tr("settings.useRawInputWithoutA"));
        rows.push_back(FixedHeight(kLevellingRowHeight, none));

        for (const auto& profile : levelling.profiles)
        {
            const bool isActive = active != nullptr && active->id == profile.id;
            // The name, and what it applies (active) or its description or captured peak.
            auto row = std::make_shared<ListRow>(mTheme, profile.name,
                                                 isActive ? Tr("settings.active")
                                                          : guitarfx::uiclient::FormatInputTrimDb(profile.gainDb),
                                                 isActive, false, [this, id = profile.id] {
                                                     mSession.Commands().SelectInputLevellingProfile(id);
                                                     CloseOverlay();
                                                 });
            row->Note(guitarfx::uiclient::InputLevellingProfileNote(profile, isActive));
            auto remove = std::make_shared<IconButton>(mTheme, mIcons, "ui-trash");
            remove->Size(36, 36)
                .IconSize(13)
                .Ink(mTheme.TextMuted())
                .AccessName(Tr("common.delete2", {{"name", profile.name}}));
            remove->onClick = [this, id = profile.id, name = profile.name] {
                OpenDelete(Tr("settings.deleteInputLevellingProfile2"),
                           Tr("settings.deleteInputLevellingProfile", {{"name", name}}), [this, id, name] {
                               mSession.Commands().DeleteInputLevellingProfile(id);
                               ShowToast(Tr("settings.inputLevellingProfileDeleted"), name, false);
                           });
            };
            rows.push_back(
                FixedHeight(kLevellingRowHeight,
                            Row({row, HGap(4), FixedWidth(36, Col({Stretch(), FixedHeight(36, remove), Stretch()}))})));
        }

        rows.push_back(VGap(6));
        auto train = std::make_shared<ListRow>(mTheme, Tr("settings.trainInputLevel"), std::string(), false, false,
                                               [this] { OpenInputLevellingTraining(); });
        train->Icon(&mIcons, "ui-io", mTheme.Accent());
        train->Note(Tr("settings.openTheTrainingDialogAnd")).TextInk(mTheme.Accent());
        rows.push_back(FixedHeight(kLevellingRowHeight, train));
        rows.push_back(std::make_shared<el::element>());
        Fill(*body, Col(rows));
        mSession.View().layout();
        mSession.View().refresh();
    };
    (*rebuild)();

    const auto& levelling = mState.inputLevelling;
    const float rowCount = static_cast<float>(levelling.profiles.size() + 2);
    // The tab strip over the profiles while the Pickup Match feature shows its tab.
    auto tabs = BuildInputLevellingTabs(anchor, false);
    const float tabsHeight = tabs ? 26.0f + 4.0f : 0.0f;
    const float height =
        std::min(tabsHeight + 16.0f + 6.0f + rowCount * kLevellingRowHeight + 6.0f + 20.0f, ViewSize().y - 40.0f);
    Ptr content = VScroll(body);

    if (tabs)
    {
        content = Col({FixedHeight(26, tabs), VGap(4), content});
    }

    ShowPopover(Pad(12, 10, 12, 10, content), anchor, std::min(430.0f, ViewSize().x - 24.0f), height);

    // After ShowPopover, which ends what an earlier panel listened to. A change from anywhere
    // (another editor, a sync) redraws the list; drawn on the next turn, never under a click.
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::InputLevelling, [this, rebuild] {
        mSession.View().post([rebuild, alive = mAlive] {
            if (*alive)
            {
                (*rebuild)();
            }
        });
    }));
    // The Pickup Match feature switched on or off: the tab strip comes or goes.
    const auto layer = std::weak_ptr<el::element>(mOverlay);
    mInstrumentSubs.push_back(
        mSession.Client().Subscribe(Topic::Session, [this, anchor, layer, strip = tabs != nullptr] {
            if (guitarfx::uiclient::pickup_match::TabShown(mState) == strip)
            {
                return;
            }

            mSession.View().post([this, anchor, layer, alive = mAlive] {
                if (*alive && mOverlay != nullptr && mOverlay == layer.lock())
                {
                    OpenInputLevelling(anchor);
                }
            });
        }));
}

void Shell::OpenInputLevellingTraining()
{
    // Whatever overlay is up goes first, so its close cannot end this dialog's training.
    CloseOverlay();
    auto& commands = mSession.Commands();
    commands.StartInputLevellingTraining();
    const int saveSerial = mState.inputLevelling.saveSerial;

    const float width = std::min(680.0f, ViewSize().x - 24.0f);
    const float inner = width - 40.0f;
    // One card each, side by side; a narrow window stacks them.
    const bool stackMetrics = width < 560.0f;
    const float cardWidth = stackMetrics ? inner : (inner - 24.0f) / 3.0f;
    const auto metric = [this, cardWidth](const char* name, const char* note, bool accent,
                                          std::shared_ptr<Text>& value) -> Ptr {
        auto l = std::make_shared<Text>(mTheme, Upper(name), 11.0f);
        l->Colour(mTheme.ModalTextMuted());
        value = std::make_shared<Text>(mTheme, "-", 28.0f, Weight::SemiBold);
        value->Colour(mTheme.ModalText());
        auto n = std::make_shared<Paragraph>(mTheme, note, cardWidth - 28.0f, 12.0f);
        n->Colour(mTheme.ModalTextSecondary());
        return Over(Pad(14, 14, 14, 12,
                        Col({FixedHeight(15, l), VGap(6), FixedHeight(34, value), VGap(6),
                             Row({el::share(el::hold_any(n)), Stretch()}), Stretch()})),
                    std::make_shared<MetricFace>(mTheme, accent));
    };
    std::shared_ptr<Text> live, captured, trim;
    auto liveCard = metric(Tr("common.livePeak"), Tr("audio.rawInputBeforeAnyTrim"), false, live);
    auto capturedCard = metric(Tr("common.capturedPeak"), Tr("audio.peakHoldSavedIntoThis"), true, captured);
    auto trimCard = metric(Tr("common.recommendedTrim"), Tr("audio.appliedGloballyBeforeTheChain"), false, trim);
    constexpr float kCardHeight = 120.0f;
    const float metricsHeight = stackMetrics ? kCardHeight * 3.0f + 24.0f : kCardHeight;
    Ptr metrics = stackMetrics
                      ? Col({FixedHeight(kCardHeight, liveCard), VGap(12), FixedHeight(kCardHeight, capturedCard),
                             VGap(12), FixedHeight(kCardHeight, trimCard)})
                      : Row({FixedWidth(cardWidth, liveCard), HGap(12), FixedWidth(cardWidth, capturedCard), HGap(12),
                             FixedWidth(cardWidth, trimCard)});
    auto status = std::make_shared<Text>(mTheme, "", 12.0f);
    status->Colour(mTheme.ModalTextSecondary());
    const auto label = [this](const char* text) {
        auto t = std::make_shared<Text>(mTheme, text, 12.0f, Weight::SemiBold);
        t->Colour(mTheme.ModalText());
        return t;
    };

    auto [nameElement, nameBox] = TextField(Tr("audio.guitarXInterfaceGainAt"), Font(Weight::Regular));
    // The description is three rows (a textarea, rows=3, maxlength=200), and Enter starts a new line in it.
    auto description = std::make_shared<TextArea>(std::string_view{}, Font(Weight::Regular),
                                                  Tr("audio.singleCoilsBridgePickupInterface"), 200);
    auto descriptionElement = el::share(
        el::layer(el::hold(VScroll(el::share(el::margin(el::rect{10.0f, 8.0f, 10.0f, 8.0f}, el::hold(description))))),
                  el::frame{}));
    std::shared_ptr<el::basic_input_box> name = nameBox;

    auto submit = [this, weakName = std::weak_ptr<el::basic_input_box>(name),
                   weakDesc = std::weak_ptr<TextArea>(description)] {
        const auto nameBox = weakName.lock();
        const auto descBox = weakDesc.lock();

        if (!nameBox)
        {
            return;
        }

        const auto text = Trimmed(nameBox->get_utf8());

        if (text.empty() || !guitarfx::uiclient::CanSaveInputLevellingTraining(mState.inputLevelling))
        {
            return;
        }

        mSession.Commands().SaveInputLevellingProfile(text, descBox ? Trimmed(descBox->get_utf8()) : std::string());
    };
    auto save = std::make_shared<Button>(mTheme, Tr("common.save"), submit, Button::Style::Primary);
    auto reset = std::make_shared<Button>(
        mTheme, Tr("common.resetPeakHold"), [this] { mSession.Commands().ResetInputLevellingTraining(); },
        Button::Style::Plain);
    // A name or description typed is not lost without asking.
    const auto leave = [this, submit, weakName = std::weak_ptr<el::basic_input_box>(name),
                        weakDesc = std::weak_ptr<TextArea>(description)] {
        const auto nameBox = weakName.lock();
        const auto descBox = weakDesc.lock();
        const auto typed = nameBox ? Trimmed(nameBox->get_utf8()) : std::string();

        if (typed.empty() && (!descBox || Trimmed(descBox->get_utf8()).empty()))
        {
            CloseOverlay();
            return;
        }

        AskToSave(Tr("presets.saveTheChangesTo",
                     {{"name", typed.empty() ? std::string(Tr("audio.inputLevelTraining")) : typed}}),
                  submit, [this] { CloseOverlay(); });
    };
    auto cancel = std::make_shared<Button>(mTheme, Tr("common.cancel"), leave, Button::Style::Plain);
    save->MinWidth(110);
    cancel->MinWidth(88);

    auto sync = [this, live, captured, trim, status, weakSave = std::weak_ptr<Button>(save),
                 weakName = std::weak_ptr<el::basic_input_box>(name), saveSerial] {
        const auto& levelling = mState.inputLevelling;

        // A save the engine accepted ends the training and the dialog; its toast says so.
        if (levelling.saveSerial != saveSerial && levelling.saveOk)
        {
            mSession.View().post([this, alive = mAlive] {
                if (*alive)
                {
                    CloseOverlay();
                }
            });
            return;
        }

        live->Set(guitarfx::uiclient::FormatInputLevelDbfs(levelling.training.livePeakDbfs));
        captured->Set(guitarfx::uiclient::FormatInputLevelDbfs(levelling.training.capturedPeakDbfs));
        trim->Set(guitarfx::uiclient::FormatInputTrimDb(levelling.training.recommendedTrimDb));
        status->Set(guitarfx::uiclient::InputLevellingTrainingStatus(levelling))
            .Colour(levelling.training.clipped ? mTheme.Error() : mTheme.ModalTextSecondary());

        if (const auto saveBtn = weakSave.lock())
        {
            const auto nameBox = weakName.lock();
            saveBtn->Enabled(guitarfx::uiclient::CanSaveInputLevellingTraining(levelling) && nameBox != nullptr &&
                             !Trimmed(nameBox->get_utf8()).empty());
        }

        mSession.View().refresh();
    };
    // The web's maxlength: 80 for the name (the description's 200 is its box's own cap).
    name->on_text = [sync, weak = std::weak_ptr<el::basic_input_box>(name)](std::string_view text) {
        if (text.size() > 80)
        {
            if (auto box = weak.lock())
            {
                box->set_text(Capped(std::string(text), 80));
            }
        }

        sync();
    };
    name->on_enter = [submit](std::string_view) {
        submit();
        return true;
    };
    name->on_escape = leave;

    auto intro = std::make_shared<Paragraph>(mTheme, Tr("audio.playTheLoudestPickingOr"), inner, 13.0f);
    intro->Colour(mTheme.ModalTextSecondary());
    reset->MinWidth(130).TextSize(12.0f).Height(34.0f);
    auto training = Over(
        Pad(14, 12, 14, 12, Row({Middle(status), Stretch(nullptr, 0.001), HGap(12), Middle(FixedHeight(34, reset))})),
        std::make_shared<TrainingFace>(mTheme));
    const float introHeight = 60.0f;

    ShowDialog({.title = Tr("audio.inputLevelTraining"),
                .body = Col({FixedHeight(introHeight, Row({el::share(el::hold_any(intro)), Stretch()})), VGap(18),
                             FixedHeight(metricsHeight, metrics), VGap(18), FixedHeight(60, training), VGap(18),
                             FixedHeight(18, label(Tr("common.profileName"))), VGap(6),
                             FixedHeight(40, PadXY(0, 2, nameElement)), VGap(10),
                             FixedHeight(18, label(Tr("common.description"))), VGap(6),
                             FixedHeight(64, PadXY(0, 2, descriptionElement))}),
                .actions = {cancel, save},
                .width = width,
                .height = kDialogHeaderHeight + kDialogFooterHeight + 10.0f + introHeight + 18.0f + metricsHeight +
                          18.0f + 60.0f + 18.0f + 24.0f + 40.0f + 10.0f + 24.0f + 64.0f,
                .onClose = leave});

    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::InputLevelling, sync));
    // Closed by Cancel, a save or a tap outside: training stops (after a save it already has).
    mOnOverlayClosed = [this] { mSession.Commands().StopInputLevellingTraining(); };
    sync();
}
} // namespace nanoq::ui
