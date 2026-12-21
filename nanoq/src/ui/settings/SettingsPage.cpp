// The settings page, as the web UI's Settings (settings-panel.html, settings.css): the sections in
// the shared section list (General, Audio & MIDI, DSP Performance, UI, Help; chips across the top at
// the compact size), each a heading over cards, and in DSP Performance and UI a row of tabs under
// the heading. A card holds rows, a label in capitals at the left and its control at the right (a
// drop-down, a switch, a slider), with a line under it saying what it does. General has software
// updates, Tone3000 and the library export; Audio & MIDI the standalone app's devices
// (DevicePage.cpp); DSP Performance the load over its tabs, then Diagnostics (DspPerformance.cpp),
// Processing (the cores and the amp model (NAM) quality) and Levels & Switching (preset switching
// and the level targets); UI the Interface (layout, controls, the native UI switch) and the
// Features every UI follows; Help the guides and what this build is. The controls are bound to the
// engine's settings (mLive), so they follow a change made anywhere, and dragging a slider is not
// interrupted by the setting it just changed coming back. The theme is the footer's, as the web UI's.

#include "config/AppConfig.generated.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/effects/PanelBackground.h"
#include "ui/shell/FrameParts.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/ControlSkin.h"

#include "IPluginHost.h"
#include "Paths.h"
#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/ParamFormat.h"
#include "uiclient/Tone3000.h"
#include "uiclient/UiShared.generated.h"
#include "uiclient/VisualizerBackground.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cmath>
#include <cstdio>

namespace nanoq::ui
{
namespace
{
constexpr const char* kOutputLimiterSetting = guitarfx::settings::kAudioDspOutputLimiterEnabled;
constexpr const char* kPresetSwitchTailSetting = guitarfx::settings::kAudioPresetSwitchTailBars;
constexpr int kPresetSwitchTailDefault = guitarfx::settings::kAudioPresetSwitchTailBarsDefault;
constexpr const char* kNamSlimmableSizeSetting = guitarfx::settings::kAudioNamSlimmableSize;
constexpr const char* kNamOversamplingSetting = guitarfx::settings::kAudioNamOversampling;
constexpr const char* kNamAntiAliasPhaseSetting = guitarfx::settings::kAudioNamAntiAliasPhase;
constexpr const char* kWebsite = guitarfx::links::kWebsite;
constexpr float kLabelWidth = 230.0f; // the longest label, INTERFACE CALIBRATION LEVEL, on one line

using frame::BoolSetting;
using frame::kDensitySetting;
using frame::kTouchControlsSetting;
using frame::NumberSetting;
using frame::StringSetting;

/// A value shown in a read-only field (.version-display): fixed-pitch 12 px text in the secondary
/// ink, on the second background with a 1 px border.
/// The effect panel's picture, small (.visualizer-background-preview): covering a box with a
/// faint edge, radius 4.
class PicturePreview final : public el::element
{
  public:
    PicturePreview(const Theme& theme, std::shared_ptr<artist::image> picture)
        : mTheme(theme), mPicture(std::move(picture))
    {
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        {
            auto state = cnv.new_state();
            cnv.begin_path();
            cnv.add_round_rect(b, 4.0f);
            cnv.clip();
            DrawImageCovering(cnv, *mPicture, b);
        }
        cnv.stroke_style(mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 4.0f);
    }

  private:
    const Theme& mTheme;
    std::shared_ptr<artist::image> mPicture;
};

class ReadOnlyField final : public el::element
{
  public:
    ReadOnlyField(const Theme& theme, std::string text) : mTheme(theme), mText(std::move(text))
    {
    }

    el::view_limits limits(const el::basic_context& ctx) const override
    {
        const float w = el::measure_text(ctx.canvas, mText, MonoFont().size(12.0f)).x + 22.0f;
        return {{w, 28.0f}, {w, 28.0f}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        cnv.fill_style(mTheme.Bar());
        cnv.fill_round_rect(b, 4.0f);
        cnv.stroke_style(mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 4.0f);
        FillText(cnv, mText, MonoFont().size(12.0f), mTheme.TextSecondary(), b.inset(10.0f, 0.0f), HAlign::Left);
    }

  private:
    const Theme& mTheme;
    std::string mText;
};
} // namespace

Ptr Shell::BuildSettingsTabs(std::initializer_list<const char*> labels, int& tab)
{
    std::vector<Ptr> row;
    int index = 0;

    for (const char* label : labels)
    {
        auto t = std::make_shared<TextTab>(mTheme, label, tab == index, 13.0f, 28.0f, 34.0f);
        t->onClick = [this, which = index, current = &tab] {
            if (*current != which)
            {
                *current = which;
                Mark(kPage);
            }
        };
        row.push_back(t);
        ++index;
    }

    row.push_back(Stretch());
    return FixedHeight(34, Row(row));
}

Ptr Shell::BuildSettingsPage()
{
    auto& commands = mSession.Commands();
    const bool standalone = mState.environment.audioDeviceSettings;
    // As Soundshed Guitar's native editor, this is Soundshed Guitar.
    const std::string productName =
        mState.environment.nativeEditor ? Tr("common.soundshedGuitar") : Tr("app.soundshedNanoQ");

    // ── The sections ──
    // Settings > Library holds behind-the-scenes admin tools (Composites, Blends, Layouts).
    // Models and IRs are managed in Tones > Models & IRs.
    mSettingsLibraryShown =
        guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::BlendTools) ||
        guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::CompositeEffects) ||
        guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::EffectLayouts);

    if (!mSettingsLibraryShown && mSettingsSection == SettingsSection::Library)
    {
        mSettingsSection = SettingsSection::General;
    }

    std::vector<std::pair<const char*, SettingsSection>> sections{{Tr("common.general"), SettingsSection::General},
                                                                  {Tr("settings.audioMidi"), SettingsSection::Audio},
                                                                  {Tr("settings.dspPerformance"), SettingsSection::Dsp},
                                                                  {Tr("settings.userInterface"), SettingsSection::Ui}};

    if (mSettingsLibraryShown)
    {
        sections.emplace_back(Tr("settings.collections"), SettingsSection::Library);
    }

    sections.emplace_back(Tr("settings.help"), SettingsSection::Help);
    SectionNav nav;

    for (const auto& [label, which] : sections)
    {
        nav.items.push_back({label, mSettingsSection == which, [this, which] {
                                 if (mSettingsSection != which)
                                 {
                                     mSettingsSection = which;
                                     Mark(kPage);
                                 }
                             }});
    }

    // The width a card's text wraps to: the page, less the side list, its margins and the card's.
    const float pageWidth = StageWidth() - (mWide ? 245.0f : 0.0f);
    const float pageSides = mWide ? 2.0f * 24.0f : metrics::kPagePad + 14.0f;
    const float textWidth = std::max(240.0f, pageWidth - pageSides - 2.0f * 16.0f - 14.0f);
    // Below this, a row's label sits over its control instead of beside it: at 640 wide the
    // 230 px labels left the controls about 260.
    const bool stacked = textWidth - kLabelWidth - 12.0f < 300.0f;
    const float labelWidth = stacked ? 0.0f : kLabelWidth + 12.0f;

    std::vector<Ptr> page;
    std::vector<Ptr> card; // the card being filled

    // An update waiting: its banner over every section.
    if (auto banner = BuildUpdateBanner(textWidth))
    {
        page.push_back(banner);
        page.push_back(VGap(18));
    }

    std::string cardTitle;

    // A section's heading (.settings-section h2).
    const auto heading = [&](const char* text) {
        auto t = std::make_shared<Text>(mTheme, text, 20.0f, Weight::SemiBold);
        page.push_back(FixedHeight(40, Middle(t)));
        page.push_back(VGap(6));
    };
    // A card (.settings-card): its title in capitals over its rows, on a raised panel.
    const auto beginCard = [&](const std::string& title) {
        card.clear();
        cardTitle = title;
    };
    const auto endCard = [&] {
        std::vector<Ptr> column;

        if (!cardTitle.empty())
        {
            auto t = std::make_shared<Text>(mTheme, Upper(cardTitle), 13.0f, Weight::SemiBold);
            t->AccessHeading(2); // a section title, to a screen reader
            column.push_back(FixedHeight(24, Middle(t)));
            column.push_back(VGap(6));
        }

        for (auto& part : card)
        {
            column.push_back(std::move(part));
        }

        card.clear();
        // Drawn only: a Surface would take the wheel, and the page would not scroll over a card.
        page.push_back(Rounded(mTheme.Card(), 8.0f, Pad(16, 14, 16, 14, Col(column))));
        page.push_back(VGap(18));
    };
    // A row: the label in capitals at the left, the control at the right.
    const auto row = [&](const char* title, Ptr control, float height = 40.0f) {
        auto l = std::make_shared<Text>(mTheme, Upper(title), 11.0f, Weight::SemiBold);
        l->AccessHeading(3); // a section title, to a screen reader
        l->Colour(mTheme.TextSecondary());

        if (stacked)
        {
            card.push_back(FixedHeight(18, l));
            card.push_back(FixedHeight(height, control));
            return;
        }

        card.push_back(FixedHeight(height, Row({FixedWidth(kLabelWidth, Middle(l)), HGap(12), control})));
    };
    // What a row does, under it.
    const auto describe = [&](const std::string& text) {
        auto p = std::make_shared<Paragraph>(mTheme, text, textWidth, 11.5f);
        p->Colour(mTheme.TextSecondary());
        card.push_back(Row({el::share(el::hold_any(p)), Stretch()}));
        card.push_back(VGap(10));
    };
    // A drop-down: `get` says which option shows, `set` hears the one chosen.
    const auto picker = [&](const char* title, std::vector<std::string> options, std::function<int()> get,
                            std::function<void(int)> set) -> Ptr {
        auto field = std::make_shared<PickerField>(mTheme, mIcons);
        field->AccessName(title);
        mLive.Bind(field, get, [options](PickerField& f, int i) {
            f.Set(i >= 0 && i < static_cast<int>(options.size()) ? options[static_cast<std::size_t>(i)] : "");
        });
        field->onClick = [this, options, get, set, weak = std::weak_ptr<PickerField>(field)] {
            auto f = weak.lock();

            if (!f)
            {
                return;
            }

            std::vector<MenuItem> items;
            const int current = get();

            for (int i = 0; i < static_cast<int>(options.size()); ++i)
            {
                items.push_back({options[static_cast<std::size_t>(i)], i == current, false, [set, i] { set(i); }});
            }

            OpenDropdown(f->Bounds(), std::move(items), std::max(160.0f, f->Bounds().width()));
        };
        return Middle(field);
    };
    const auto pick = [&](const char* title, std::vector<std::string> options, std::function<int()> get,
                          std::function<void(int)> set) { row(title, picker(title, std::move(options), get, set)); };
    // A switch (.toggle-switch).
    const auto toggle = [&](const char* title, std::function<bool()> get, std::function<void(bool)> set) {
        auto sw = std::make_shared<ToggleSwitch>(mTheme);
        sw->AccessName(title);
        mLive.Bind(sw, get, &ToggleSwitch::Set);
        sw->onClick = [get, set] { set(!get()); };
        row(title, Row({Middle(sw), Stretch()}));
    };
    const auto boolOr = [this](const char* key, bool def) { return BoolSetting(mState.appSettings, key, def); };
    const auto setBool = [&commands](const char* key) {
        return [&commands, key](bool on) { commands.SetSetting(key, on); };
    };
    // A number field with its step arrows and unit (the web UI's number inputs), for a setting
    // over [lo, hi]: the arrows step it by `step` (Shift a tenth of that), or a number is typed in.
    const auto number = [&](const char* title, const char* key, double lo, double hi, double def, double step,
                            const char* unit, int decimals) {
        auto field = std::make_shared<Stepper>(mTheme, 96.0f);
        field->AccessName(std::string(title) + ", " + unit);
        const auto set = [&commands, key, lo, hi, decimals](double v) {
            const double scale = std::pow(10.0, decimals);
            commands.SetSetting(key, std::round(std::clamp(v, lo, hi) * scale) / scale);
        };
        const auto get = [this, key, lo, hi, def] {
            return std::clamp(NumberSetting(mState.appSettings, key, def), lo, hi);
        };
        const auto format = [decimals](double v) {
            char text[32];
            std::snprintf(text, sizeof(text), "%.*f", decimals, v);
            return std::string(text);
        };
        field->onStep = [get, set, step](int direction, bool fine) {
            set(get() + direction * (fine ? step * 0.1 : step));
        };
        field->editText = [get, format] { return format(get()); };
        field->onTyped = [set](const std::string& typed) {
            char* end = nullptr;
            const double v = std::strtod(typed.c_str(), &end);

            if (end != typed.c_str() && std::isfinite(v))
            {
                set(v);
            }
        };
        mLive.Bind(field, get, [format](Stepper& f, double v) { f.Set(format(v)); });
        auto u = std::make_shared<Text>(mTheme, unit, metrics::kSmallText);
        u->Colour(mTheme.TextSecondary());
        row(title, Row({Middle(field), HGap(8), Middle(u), Stretch()}), 44.0f);
    };
    const auto button = [&](const std::string& text, std::function<void()> onClick, bool primary = false) {
        auto b = std::make_shared<Button>(mTheme, text, std::move(onClick),
                                          primary ? Button::Style::Primary : Button::Style::Plain);
        b->MinWidth(160).TextSize(metrics::kSmallText);
        return Row({Middle(FixedHeight(32, b)), Stretch()});
    };

    switch (mSettingsSection)
    {
    case SettingsSection::General: {
        heading(Tr("settings.softwareUpdates"));
        beginCard(Tr("settings.currentVersion"));
        row(productName.c_str(), Row({Middle(std::make_shared<ReadOnlyField>(
                                          mTheme, mState.environment.version.empty() ? std::string(Tr("common.unknown"))
                                                                                     : mState.environment.version)),
                                      Stretch()}));
        endCard();
        beginCard(Tr("settings.appUpdates"));
        toggle(
            Tr("settings.checkForUpdatesOnStartup"),
            [boolOr] {
                return boolOr(guitarfx::settings::kAppUpdateCheckEnabled,
                              guitarfx::settings::kAppUpdateCheckEnabledDefault);
            },
            setBool(guitarfx::settings::kAppUpdateCheckEnabled));
        describe(Tr("settings.automaticallyChecksIfANewVersion", {{"productName", productName}}));

        if (mUpdate)
        {
            card.push_back(FixedHeight(44, button(
                                               Tr("settings.versionIsAvailable", {{"latestVersion", mUpdate->version}}),
                                               [this] { OpenUpdateDialog(); }, true)));
        }

        endCard();

        if (guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::Tone3000))
        {
            heading("Tone3000");
            beginCard(Tr("settings.tone3000Account"));
            auto& tones = mSession.Tones();
            const bool signedIn = tones.Tone3000SignedIn();
            const bool pending = tones.Tone3000SignInPending();
            const auto username = tones.Tone3000Username();

            if (signedIn)
            {
                auto signOut = std::make_shared<Button>(
                    mTheme, Tr("common.signOut2"),
                    [this] {
                        mSession.Tones().SignOutTone3000();
                        Mark(kPage);
                    },
                    Button::Style::Plain);
                signOut->MinWidth(110).TextSize(metrics::kSmallText);
                row(Tr("common.account"), Row({Middle(FixedHeight(32, signOut)), Stretch()}));
                describe(username.empty() ? Tr("tone3000.signedInToTone3000Favourites")
                                          : Tr("tone3000.signedInAsFavouritesEnabled", {{"username", username}}));
            }
            else if (pending)
            {
                auto cancelBtn = std::make_shared<Button>(
                    mTheme, Tr("common.cancel"),
                    [this] {
                        mSession.Tones().CancelTone3000SignIn();
                        Mark(kPage);
                    },
                    Button::Style::Plain);
                cancelBtn->MinWidth(110).TextSize(metrics::kSmallText);
                row(Tr("common.account"), Row({Middle(FixedHeight(32, cancelBtn)), Stretch()}));
                describe(Tr("settings.waitingForBrowserSignIn"));
            }
            else
            {
                auto signIn = std::make_shared<Button>(
                    mTheme, Tr("common.signInWithTone3000"),
                    [this] {
                        mSession.Tones().StartTone3000SignIn();
                        Mark(kPage);
                    },
                    Button::Style::Primary);
                signIn->MinWidth(180).TextSize(metrics::kSmallText);
                row(Tr("common.account"), Row({Middle(FixedHeight(32, signIn)), Stretch()}));
                describe(!tones.Tone3000OAuthError().empty() ? tones.Tone3000OAuthError()
                                                             : Tr("settings.notSignedInSignIn"));
            }

            auto check = std::make_shared<Button>(
                mTheme, Tr("settings.checkApiHealth"),
                [this] {
                    if (mTone3000HealthChecking)
                    {
                        return;
                    }

                    mTone3000HealthChecking = true;
                    mTone3000Health = Tr("tone3000.apiHealthChecking");
                    Mark(kPage);
                    mSession.Tones().CheckTone3000Health(
                        [this, alive = std::weak_ptr<bool>(mAlive)](const std::string& health) {
                            if (alive.lock())
                            {
                                mTone3000HealthChecking = false;
                                mTone3000Health = health;
                                Mark(kPage);
                            }
                        });
                },
                Button::Style::Plain);
            check->MinWidth(160).TextSize(metrics::kSmallText).Enabled(!mTone3000HealthChecking);
            row(Tr("settings.soundshedApiHealth"), Row({Middle(FixedHeight(32, check)), Stretch()}));
            describe(mTone3000Health);

            endCard();
        }

        // Library: export presets/blends (Resource Library) and riff storage path (Riff Library).
        const bool showResourceLib =
            guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::ResourceLibrary);
        const bool showRiffLib = guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::RiffLibrary);

        // Library Indexing is under it whatever is switched off.
        heading(Tr("common.library"));

        if (showResourceLib)
        {
            beginCard(Tr("settings.exportPresetsBlends"));
            {
                auto export_ = std::make_shared<Button>(
                    mTheme, Tr("settings.exportLibrary"),
                    [this, &commands] { commands.ExportLibraryArchive(mLibraryExportAll); }, Button::Style::Plain);
                export_->TextSize(metrics::kSmallText);
                auto kind = std::make_shared<Text>(mTheme, ".soundshed-library.zip", metrics::kSmallText);
                kind->Colour(mTheme.TextSecondary());
                row(Tr("settings.resources"),
                    Row({picker(
                             Tr("settings.resources"),
                             {Tr("settings.onlyResourcesUsedByPresets"), Tr("settings.allResourcesInLibrary")},
                             [this] { return mLibraryExportAll ? 1 : 0; },
                             [this](int i) { mLibraryExportAll = i == 1; }),
                         HGap(8), Middle(FixedHeight(32, export_)), HGap(8), Middle(kind), Stretch()}));
            }
            describe(Tr("settings.exportsYourPresetsAndEvery"));
            endCard();
        }

        // Active indexing (the engine's kActiveIndexingSettingKey): only the standalone scans.
        beginCard(Tr("settings.libraryIndexing"));
        toggle(
            Tr("settings.activeIndexing"),
            [boolOr] {
                return boolOr(guitarfx::settings::kResourcesFolderBrowserActiveIndexing,
                              guitarfx::settings::kResourcesFolderBrowserActiveIndexingDefault);
            },
            setBool(guitarfx::settings::kResourcesFolderBrowserActiveIndexing));
        describe(Tr("settings.checksYourModelAndIr"));
        endCard();

        if (showRiffLib)
        {
            if (!mState.riffs.known)
            {
                commands.GetRiffLibrary();
            }

            if (!mRiffPathBox)
            {
                auto [element, box] =
                    el::input_box("C:\\Users\\you\\Documents\\SoundshedRiffs", Font(Weight::Regular), 1.0f);
                mRiffPathBox = box;
                mRiffPathField = el::share(std::move(element));
            }

            if (mRiffPathShown != mState.riffs.path && !mRiffPathBox->is_focus())
            {
                mRiffPathShown = mState.riffs.path;
                mRiffPathBox->set_text(mRiffPathShown);
            }

            const auto setPath = [this] {
                const auto text = mRiffPathBox ? mRiffPathBox->get_utf8() : std::string();
                const auto first = text.find_first_not_of(" \t");
                const auto path = first == std::string::npos
                                      ? std::string()
                                      : text.substr(first, text.find_last_not_of(" \t") - first + 1);

                if (path.empty())
                {
                    ShowToast(Tr("riffs.riffLibraryPathIsRequired"), {}, true);
                    return;
                }

                mSession.Commands().SetRiffLibraryPath(path);
            };
            mRiffPathBox->on_enter = [setPath](std::string_view) {
                setPath();
                return true;
            };

            auto setBtn = std::make_shared<Button>(mTheme, Tr("common.setPath"), setPath, Button::Style::Primary);
            setBtn->MinWidth(84).TextSize(metrics::kSmallText);
            auto refreshBtn = std::make_shared<Button>(
                mTheme, Tr("common.refresh"), [this] { mSession.Commands().GetRiffLibrary(); }, Button::Style::Plain);
            refreshBtn->MinWidth(76).TextSize(metrics::kSmallText);

            beginCard(Tr("settings.riffLibraryStorage"));
            row(Tr("settings.libraryPath"),
                Row({FixedWidth(std::max(180.0f, textWidth - labelWidth - 180.0f),
                                Middle(FixedHeight(32, Rounded(mTheme.Tertiary(), 4.0f, mRiffPathField)))),
                     HGap(8), Middle(FixedHeight(32, setBtn)), HGap(8), Middle(FixedHeight(32, refreshBtn)),
                     Stretch()}));
            describe(Tr("settings.setsWhereRiffTakesAnd"));
            endCard();
        }

        break;
    }
    case SettingsSection::Audio: {
        heading(Tr("settings.audioMidi"));

        // The devices are the standalone app's (DevicePage.cpp); in a plugin the host sets them.
        // The Signal Path Test is under them in both.
        beginCard(Tr("common.audioDevice"));

        if (standalone)
        {
            card.push_back(BuildDeviceSection());
        }
        else
        {
            describe(Tr("settings.theHostChoosesTheAudio"));
        }

        row(Tr("common.signalPathTest"),
            button(Tr("settings.runSignalPathTest"), [&commands] { commands.RunSignalPathTest(); }), 44.0f);
        endCard();

        if (standalone && mState.device.known)
        {
            beginCard(Tr("common.midiDevices"));
            card.push_back(BuildDeviceSection(true));
            endCard();
        }

        beginCard(Tr("common.signalPath"));
        toggle(
            Tr("midi.showEffectChannelsChoice"),
            [boolOr] {
                return boolOr(guitarfx::settings::kAudioSignalPathChannelModeControl,
                              guitarfx::settings::kAudioSignalPathChannelModeControlDefault);
            },
            setBool(guitarfx::settings::kAudioSignalPathChannelModeControl));
        describe(Tr("midi.addsAChannelsChoiceTo"));
        endCard();
        break;
    }
    case SettingsSection::Dsp: {
        heading(Tr("settings.dspPerformance"));
        page.push_back(BuildDspFigures());
        page.push_back(VGap(4));
        {
            auto p = std::make_shared<Paragraph>(mTheme, Tr("settings.dspLoadIsTheShare"), textWidth + 32.0f, 11.5f);
            p->Colour(mTheme.TextSecondary());
            page.push_back(Row({el::share(el::hold_any(p)), Stretch()}));
        }
        page.push_back(VGap(10));
        page.push_back(BuildSettingsTabs(
            {Tr("common.diagnostics"), Tr("settings.processing"), Tr("settings.levelsSwitching")}, mDspSettingsTab));
        page.push_back(VGap(12));

        if (mDspSettingsTab == 0)
        {
            {
                auto p = std::make_shared<Paragraph>(mTheme, Tr("settings.signalLevelsHeadroomAndClipping"),
                                                     textWidth + 32.0f, 11.5f);
                p->Colour(mTheme.TextSecondary());
                page.push_back(Row({el::share(el::hold_any(p)), Stretch()}));
                page.push_back(VGap(10));
            }
            beginCard("");
            card.push_back(BuildDspDiagnostics(textWidth));
            endCard();
        }
        else if (mDspSettingsTab == 1)
        {
            beginCard(Tr("settings.processing"));
            {
                // The standalone app and the plugins keep their own choice, as in the web UI.
                const char* key = mState.environment.standalone
                                      ? guitarfx::settings::kAudioProcessingMultiCoreStandalone
                                      : guitarfx::settings::kAudioProcessingMultiCorePlugin;
                // On by default in the standalone app only, as the engine has it (SettingsKeys.h).
                const bool byDefault = mState.environment.standalone;
                toggle(
                    Tr("settings.useMultipleCpuCores"), [boolOr, key, byDefault] { return boolOr(key, byDefault); },
                    setBool(key));
                describe(Tr("settings.spreadsHeavyChainsStereoNam"));
            }
            toggle(
                Tr("settings.fastNamEngine"),
                [boolOr] {
                    return boolOr(guitarfx::settings::kAudioNamFusedEngine,
                                  guitarfx::settings::kAudioNamFusedEngineDefault);
                },
                setBool(guitarfx::settings::kAudioNamFusedEngine));
            describe(Tr("settings.runsNamAmpAndEffect"));
            endCard();

            beginCard(Tr("settings.namProcessingQuality"));
            {
                auto quality = std::make_shared<ParamSlider>(mTheme, "");
                quality->AccessName(Tr("settings.namProcessingQuality"));
                quality->onChange = [&commands](double v) {
                    commands.SetSetting(kNamSlimmableSizeSetting, std::round(v * 100.0) / 100.0);
                };
                quality->onReset = [&commands] { commands.SetSetting(kNamSlimmableSizeSetting, 1.0); };
                mLive.Bind(
                    quality,
                    [this] {
                        return std::clamp(NumberSetting(mState.appSettings, kNamSlimmableSizeSetting, 1.0), 0.0, 1.0);
                    },
                    [](ParamSlider& s, double v) { s.Update(v, ""); });
                // Min and Max at its ends (.nam-quality-endpoint), not a figure.
                const auto end = [this](const char* text) {
                    auto t = std::make_shared<Text>(mTheme, text, metrics::kSmallText);
                    t->Colour(mTheme.TextSecondary());
                    // Level with the track, under the slider's (empty) value line.
                    return Pad(0, 16, 0, 0, Middle(t));
                };
                row(Tr("settings.adjustQuality"),
                    Row({end(Tr("common.min")), HGap(10),
                         FixedWidth(std::min(360.0f, textWidth - labelWidth - 80.0f), Middle(quality)), HGap(10),
                         end(Tr("common.max")), Stretch()}),
                    52.0f);
            }
            describe(Tr("settings.adjustQualityWhileWatchingDsp"));
            pick(
                Tr("settings.oversampling"), {Tr("common.off"), "2x", "4x", "8x", "16x", "32x"},
                [this] {
                    return std::clamp(static_cast<int>(NumberSetting(mState.appSettings, kNamOversamplingSetting, 0)),
                                      0, 5);
                },
                [&commands](int i) { commands.SetSetting(kNamOversamplingSetting, i); });
            describe(Tr("settings.rendersNamModelsAtA"));
            pick(
                Tr("settings.aaFilter"),
                {Tr("settings.minimumPhase"), Tr("settings.linearShort"), Tr("settings.linearLong")},
                [this] {
                    return std::clamp(static_cast<int>(NumberSetting(mState.appSettings, kNamAntiAliasPhaseSetting, 0)),
                                      0, 2);
                },
                [&commands](int i) { commands.SetSetting(kNamAntiAliasPhaseSetting, i); });
            describe(Tr("settings.antiAliasFilterForThe"));
            endCard();
        }
        else
        {
            beginCard(Tr("settings.presetSwitching"));
            pick(
                Tr("settings.carryDelayReverbTails"), {Tr("common.off"), "1 bar", "2 bars", "3 bars", "4 bars"},
                [this] {
                    return std::clamp(static_cast<int>(NumberSetting(mState.appSettings, kPresetSwitchTailSetting,
                                                                     kPresetSwitchTailDefault)),
                                      0, 4);
                },
                [&commands](int i) { commands.SetSetting(kPresetSwitchTailSetting, i); });
            describe(Tr("settings.letsThePresetYouJust"));
            endCard();

            beginCard(Tr("settings.advancedDspLevelTargets"));
            describe(Tr("settings.targetLevelWhenAutoLevelling"));
            number(Tr("settings.outputProtectionCeiling"), guitarfx::settings::kAudioDspOutputProtectionCeilingDbfs,
                   guitarfx::settings::kAudioDspOutputProtectionCeilingDbfsMin,
                   guitarfx::settings::kAudioDspOutputProtectionCeilingDbfsMax,
                   guitarfx::settings::kAudioDspOutputProtectionCeilingDbfsDefault, 0.1, "dBFS", 1);
            describe(Tr("settings.theLevelTheOutputLimiter"));
            toggle(
                Tr("settings.outputLimiter"),
                [boolOr] {
                    return boolOr(kOutputLimiterSetting, guitarfx::settings::kAudioDspOutputLimiterEnabledDefault);
                },
                setBool(kOutputLimiterSetting));
            describe(Tr("settings.catchesPeaksAtTheVery"));
            toggle(
                Tr("settings.fullLevelOnMonoOutputs"),
                [boolOr] {
                    return boolOr(guitarfx::settings::kAudioDspMonoOutputUnity,
                                  guitarfx::settings::kAudioDspMonoOutputUnityDefault);
                },
                setBool(guitarfx::settings::kAudioDspMonoOutputUnity));
            {
                // In a plugin, what this instance runs: it keeps the value it was added with.
                std::string text = Tr("settings.aCentredRigSits3");
                const auto instance = mState.mixer.monoOutputUnity;

                if (!mState.environment.standalone && instance)
                {
                    const bool setting = boolOr(guitarfx::settings::kAudioDspMonoOutputUnity,
                                                guitarfx::settings::kAudioDspMonoOutputUnityDefault);
                    const char* value = *instance ? "on" : "off";
                    text += " ";
                    text += *instance == setting
                                ? Tr("settings.thisInstance", {{"instanceValue", value}})
                                : Tr("settings.thisInstanceKeepsItsOwnValue", {{"instanceValue", value}});
                }

                describe(text);
            }
            toggle(
                Tr("settings.namAutoInputCalibration"),
                [boolOr] {
                    return boolOr(guitarfx::settings::kAudioNamAutoInputCalibration,
                                  guitarfx::settings::kAudioNamAutoInputCalibrationDefault);
                },
                setBool(guitarfx::settings::kAudioNamAutoInputCalibration));
            describe(Tr("settings.automaticallyCorrectNamInputLevel"));
            number(Tr("settings.interfaceCalibrationLevel"), guitarfx::settings::kAudioNamInterfaceCalibrationLevelDbu,
                   guitarfx::settings::kAudioNamInterfaceCalibrationLevelDbuMin,
                   guitarfx::settings::kAudioNamInterfaceCalibrationLevelDbuMax,
                   guitarfx::settings::kAudioNamInterfaceCalibrationLevelDbuDefault, 0.5, "dBu", 1);
            describe(Tr("settings.referenceLevelOfYourAudio"));
            endCard();
        }

        break;
    }
    case SettingsSection::Ui: {
        heading(Tr("settings.userInterface"));
        page.push_back(BuildSettingsTabs({Tr("settings.interface"), Tr("settings.features")}, mUiSettingsTab));
        page.push_back(VGap(12));

        if (mUiSettingsTab == 0)
        {
            if (const auto& languages = mState.environment.languages; languages.size() > 1)
            {
                std::vector<std::string> names;

                for (const auto& language : languages)
                {
                    names.push_back(language.name);
                }

                beginCard(Tr("settings.language"));
                pick(
                    Tr("settings.language"), names,
                    [this] {
                        const auto chosen = StringSetting(mState.appSettings, guitarfx::settings::kUiLanguage,
                                                          guitarfx::settings::kUiLanguageDefault);
                        const auto& offered = mState.environment.languages;
                        const auto it = std::find_if(offered.begin(), offered.end(),
                                                     [&chosen](const auto& l) { return l.code == chosen; });
                        return it == offered.end() ? 0 : static_cast<int>(it - offered.begin());
                    },
                    [this, &commands](int i) {
                        const auto& offered = mState.environment.languages;

                        if (i >= 0 && i < static_cast<int>(offered.size()))
                        {
                            commands.SetSetting(guitarfx::settings::kUiLanguage,
                                                offered[static_cast<std::size_t>(i)].code);
                        }
                    });
                describe(Tr("settings.languageTakesEffect"));
                endCard();
            }

            beginCard(Tr("common.layout"));
            pick(
                Tr("settings.layoutDensity"), {Tr("common.autoLayout"), Tr("common.compact"), Tr("common.full")},
                [this] {
                    const auto density = StringSetting(mState.appSettings, kDensitySetting, "auto");
                    return density == "compact" ? 1 : density == "full" ? 2 : 0;
                },
                [&commands](int i) {
                    commands.SetSetting(kDensitySetting, i == 1 ? "compact" : i == 2 ? "full" : "auto");
                });
            describe(Tr("settings.autoAdaptsTheInterfaceTo"));
            // Hit areas for a finger (Shell::TouchSizes): Auto has them on a touch-first device.
            pick(
                Tr("settings.touchSizes"), {Tr("common.auto"), Tr("common.on2"), Tr("common.off")},
                [this] {
                    const auto touch = StringSetting(mState.appSettings, kTouchControlsSetting, "auto");
                    return touch == "on" ? 1 : touch == "off" ? 2 : 0;
                },
                [&commands](int i) {
                    commands.SetSetting(kTouchControlsSetting, i == 1 ? "on" : i == 2 ? "off" : "auto");
                });
            toggle(
                Tr("settings.transitionAnimations"),
                [boolOr] {
                    return boolOr(guitarfx::settings::kUiTransitionAnimations,
                                  guitarfx::settings::kUiTransitionAnimationsDefault);
                },
                setBool(guitarfx::settings::kUiTransitionAnimations));
            describe(Tr("settings.transitionAnimationsHint"));
            endCard();
            beginCard(Tr("common.controls"));
            toggle(
                Tr("settings.mouseWheelAdjustsControls"),
                [boolOr] {
                    return boolOr(guitarfx::settings::kUiMouseWheelAdjustsControls,
                                  guitarfx::settings::kUiMouseWheelAdjustsControlsDefault);
                },
                setBool(guitarfx::settings::kUiMouseWheelAdjustsControls));
            describe(Tr("settings.turnOffToStopThe"));
            endCard();

            // The player's own picture behind the effect panel (visualizerBackground.ts): Choose
            // or Change Image, Remove, a preview, and its Fade.
            beginCard(Tr("settings.effectPanelBackground"));
            {
                namespace vb = guitarfx::uiclient::visualizer_background;
                mSettingsPanelBackground = vb::Url(mState.appSettings).value_or(std::string());
                const bool hasPicture = !mSettingsPanelBackground.empty();
                auto choose = std::make_shared<Button>(
                    mTheme, hasPicture ? Tr("common.changeImage") : Tr("common.chooseImage"),
                    [&commands] { commands.BrowseUiBackgroundImage(); }, Button::Style::Plain);
                choose->TextSize(metrics::kSmallText);
                auto remove = std::make_shared<Button>(
                    mTheme, Tr("common.remove"), [&commands] { commands.ClearUiBackgroundImage(); },
                    Button::Style::Plain);
                remove->TextSize(metrics::kSmallText).Enabled(hasPicture);
                row(Tr("common.image"),
                    Row({Middle(FixedHeight(32, choose)), HGap(8), Middle(FixedHeight(32, remove)), Stretch()}));

                if (const auto picture = PanelBackgroundImage(mState.appSettings))
                {
                    // 96 tall, under the controls (.visualizer-background-preview).
                    auto preview = std::make_shared<PicturePreview>(mTheme, picture);
                    card.push_back(Row({HGap(stacked ? 0.0f : kLabelWidth + 12.0f), FixedHeight(96, preview)}));
                    card.push_back(VGap(8));
                }

                auto fade = std::make_shared<ParamSlider>(mTheme, "");
                fade->AccessName(Tr("settings.fade"));
                fade->Disabled(!hasPicture); // nothing to fade without a picture

                auto percent = std::make_shared<Text>(mTheme, "", metrics::kSmallText);
                percent->Colour(mTheme.TextSecondary());
                percent->Fixed(true);
                const auto fromSlider = [](double v) {
                    return static_cast<int>(std::lround(std::clamp(v, 0.0, 1.0) * vb::kFadeMax / vb::kFadeStep)) *
                           vb::kFadeStep;
                };
                auto dragged = std::make_shared<int>(-1);
                fade->onChange = [this, percent, dragged, fromSlider](double v) {
                    *dragged = fromSlider(v);
                    percent->Set(std::to_string(*dragged) + "%");
                    mSession.Repaint(*percent);
                };
                // Drawn while dragging, stored once let go.
                fade->onRelease = [&commands, dragged] {
                    if (*dragged >= 0)
                    {
                        commands.SetSetting(vb::kFadeSetting, *dragged);
                        *dragged = -1;
                    }
                };
                fade->onReset = [&commands] { commands.SetSetting(vb::kFadeSetting, vb::kFadeDefault); };
                mLive.Bind(
                    fade, [this] { return vb::Fade(mState.appSettings); },
                    [](ParamSlider& s, int f) { s.Update(static_cast<double>(f) / vb::kFadeMax, ""); });
                mLive.Bind(
                    percent, [this] { return vb::Fade(mState.appSettings); },
                    [](Text& t, int f) { t.Set(std::to_string(f) + "%"); });
                row(Tr("settings.fade"),
                    Row({FixedWidth(std::min(300.0f, textWidth - labelWidth - 80.0f), Middle(fade)), HGap(10),
                         Pad(0, 16, 0, 0, Middle(FixedWidth(44, percent))), Stretch()}),
                    52.0f);
                describe(Tr("settings.yourOwnPictureBehindThe"));
            }
            endCard();

            // Hosted in Soundshed Guitar, which can draw itself with either UI: the way back to the web
            // UI is the theme flyout's App UI choice (ThemeFlyout.cpp), as the web UI's way here is.
            // Where there is no way back, on Windows, say why. Not on Linux, where this is simply
            // the app's UI (IPluginHost::NativeEditorOnly).
#if defined(_WIN32)

            if (mState.environment.nativeEditorOnly)
            {
                beginCard(Tr("settings.nativeUi"));
                describe(Tr("settings.thisCopyOfSoundshedGuitar"));
                endCard();
            }

#endif

            if (mState.environment.runeNativeEditor)
            {
                beginCard(Tr("settings.nativeUiExperimental"));
                toggle(
                    Tr("settings.useRustRuneForNano"),
                    [boolOr] { return boolOr(guitarfx::kRuneNativeEditorSettingKey, false); },
                    setBool(guitarfx::kRuneNativeEditorSettingKey));
                // Where Nano is the only UI there is no Theme menu choice to mention.
                describe(Tr(mState.environment.nativeEditorOnly ? "settings.whenNativeNanoUiIsSelected"
                                                                : "settings.whenNativeNanoUiIs"));
                endCard();
            }

            // For comparing the UIs: the host puts all of them in tabs (UiCompareEditor).
            if (mState.environment.compareEditors)
            {
                beginCard(Tr("settings.compareUisDebug"));
                toggle(
                    Tr("settings.showAllUisInTabs"),
                    [boolOr] { return boolOr(guitarfx::kCompareEditorsSettingKey, false); },
                    setBool(guitarfx::kCompareEditorsSettingKey));
                describe(Tr("settings.showAllUisInTabsHint"));
                endCard();
            }
        }
        else
        {
            {
                auto p = std::make_shared<Paragraph>(mTheme, Tr("settings.simplifyTheOptionsAvailableIn"),
                                                     textWidth + 32.0f, 11.5f);
                p->Colour(mTheme.TextSecondary());
                page.push_back(Row({el::share(el::hold_any(p)), Stretch()}));
                page.push_back(VGap(10));
            }

            // Core features are on unless switched off; power features off unless switched on.
            for (const auto& group : guitarfx::features::kGroups)
            {
                beginCard(TrText(group.title));
                describe(TrText(group.description));

                for (const auto& info : guitarfx::features::kAll)
                {
                    if (info.core != group.core)
                    {
                        continue;
                    }

                    const auto feature = info.id;

                    // The Resource Library row shows only while Blend Tools is on, as the web UI's.
                    if (feature == guitarfx::uiclient::Feature::ResourceLibrary &&
                        !guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::BlendTools))
                    {
                        continue;
                    }

                    toggle(
                        TrText(info.label),
                        [this, feature] { return guitarfx::uiclient::IsFeatureEnabled(mState, feature); },
                        setBool(info.key));
                    describe(TrText(info.description));
                }

                endCard();
            }

            if (guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::FactoryPresetArchives))
            {
                beginCard(Tr("settings.factoryPresetArchives"));
                toggle(
                    Tr("settings.loadFactoryPresetArchivesOn"),
                    [boolOr] {
                        return boolOr(guitarfx::settings::kFactoryPresetsArchiveLoadingEnabled,
                                      guitarfx::settings::kFactoryPresetsArchiveLoadingEnabledDefault);
                    },
                    setBool(guitarfx::settings::kFactoryPresetsArchiveLoadingEnabled));
                describe(Tr("settings.disableThisWhileAuthoringFactory"));
                toggle(
                    Tr("settings.includeMyEffectPresetsIn"),
                    [boolOr] {
                        return boolOr(guitarfx::settings::kFactoryPresetsExportIncludesEffectPresets,
                                      guitarfx::settings::kFactoryPresetsExportIncludesEffectPresetsDefault);
                    },
                    setBool(guitarfx::settings::kFactoryPresetsExportIncludesEffectPresets));
                describe(Tr("settings.folderAndAllPresetExports"));
                endCard();
            }

            beginCard("");
            describe(Tr("settings.sharedWithSoundshedGuitarSome"));
            endCard();
        }

        break;
    }
    case SettingsSection::Library: {
        heading(Tr("settings.collections"));

        if (guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::ResourceLibrary))
        {
            beginCard(Tr("common.library"));
            describe(Tr("settings.browseTagAndTidyYour"));
            auto openBtn = std::make_shared<Button>(
                mTheme, Tr("common.openLibrary"), [this] { OpenModelsIrs(false); }, Button::Style::Primary);
            openBtn->TextSize(metrics::kSmallText);
            card.push_back(FixedHeight(32, Row({FixedWidth(200, openBtn), Stretch()})));
            endCard();
        }

        const bool hasAdvanced =
            guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::CompositeEffects) ||
            guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::BlendTools) ||
            guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::EffectLayouts);

        if (hasAdvanced)
        {
            page.push_back(BuildLibraryAdvancedSection(textWidth));
            page.push_back(VGap(18));
        }

        break;
    }
    case SettingsSection::Help: {
        heading(Tr("settings.help"));

        for (const auto& topic : guitarfx::uiclient::shared::kHelpTopics)
        {
            beginCard(TrText(topic.title));
            describe(TrText(topic.body));

            if (topic.linkUrl[0] != '\0')
            {
                card.push_back(FixedHeight(
                    40, button(topic.linkLabel, [&commands, url = topic.linkUrl] { commands.OpenUrl(url); })));
            }

            endCard();
        }

        beginCard(Tr("settings.about"));
        const auto line = [&](const char* title, const std::string& value) {
            auto v = std::make_shared<Text>(mTheme, value, metrics::kTextSize, Weight::Medium);
            row(title, Middle(v), 30.0f);
        };
        line(Tr("settings.product"), productName);
        line(Tr("settings.engine"),
             mState.environment.version.empty() ? Tr("settings.soundshedEngine") : mState.environment.version);
        line(Tr("settings.interface"),
             mState.environment.nativeEditor ? Tr("settings.nativeEditor") : Tr("settings.nativeNoJuce"));
        // As UTF-8, which the text expects: path::string() converts through the ANSI code page on
        // Windows, where a user name that page cannot spell throws, and opening Settings took the
        // app down with it.
        line(Tr("common.profile"), guitarfx::util::PathToUtf8(ProfileFolder()));
        card.push_back(VGap(6));
        card.push_back(FixedHeight(40, button("soundshed.com", [&commands] { commands.OpenUrl(kWebsite); })));

        endCard();
        break;
    }
    }

    auto content = VScroll(mWide ? Pad(24, 20, 24, 12, Col(page))
                                 : Pad(metrics::kPagePad, metrics::kPagePadTop, 14, 12, Col(page)));
    auto title = std::make_shared<Text>(mTheme, Tr("common.settings"), 16.0f, Weight::SemiBold);
    title->AccessHeading(1);
    auto closeBtn = std::make_shared<IconButton>(mTheme, mIcons, "ui-close", IconButton::Look::Boxed);
    closeBtn->Label(Tr("common.close"), 12.0f).Size(78.0f, 30.0f).IconSize(14.0f);
    closeBtn->AccessName(Tr("settings.closeSettings"));
    closeBtn->Tooltip(Tr("settings.closeSettingsEsc"));
    closeBtn->onClick = [this] { CloseSettings(); };
    const float headerPadX = mWide ? 24.0f : metrics::kPagePad;
    auto header = FixedHeight(44, Pad(headerPadX, 8, headerPadX, 6, Row({Middle(title), Stretch(), Middle(closeBtn)})));
    auto headerRule = FixedHeight(1, Fill(mTheme.Text().opacity(0.06f), std::make_shared<el::element>()));
    return Dressed(mTheme, mTheme.Background(), &Backdrops::main,
                   Col({header, headerRule, WithSectionNav(std::move(nav), content)}));
}
} // namespace nanoq::ui
