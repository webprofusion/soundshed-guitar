// The Jam page in a phone-sized window (shell/PageBar.cpp): the menu of its sections, and the panels
// that hold what is not reached for while playing. What is on the bars is put there by the sections
// themselves. As Rune's jam/phone.rs and scale_guide_controls.rs.

#include "ui/dialogs/DialogChrome.h"
#include "ui/jam/ScaleGuideDraw.h"
#include "ui/shell/FrameParts.h"
#include "ui/shell/Shell.h"

#include "music/ScaleGuideView.h"
#include "ui/UiText.h"
#include "ui/widgets/TextDraw.h"
#include "uiclient/ScaleGuide.h"

#include <algorithm>
#include <utility>

namespace nanoq::ui
{
namespace sg = guitarfx::uiclient::scaleguide;

namespace
{
constexpr float kNeckPanel = 330.0f;
constexpr float kRiffFiltersPanel = 260.0f;
constexpr float kPracticeProjectPanel = 290.0f;
} // namespace

Shell::PageBar Shell::JamBar()
{
    struct Entry
    {
        std::string name;
        JamSection section;
        std::string mode; // which of the Scale Guide's three
    };

    std::vector<Entry> pages;

    for (const auto section : JamSections())
    {
        switch (section)
        {
        case JamSection::BackingTracks:
            pages.push_back({Tr("jam.backingTracks"), section, {}});
            break;
        case JamSection::Scales:
            pages.push_back({Tr("common.scales"), section, "scale"});
            pages.push_back({Tr("common.chords"), section, "chord"});
            pages.push_back({Tr("common.arpeggios"), section, "arpeggio"});
            break;
        case JamSection::Riffs:
            pages.push_back({Tr("jam.riffLibrary"), section, {}});
            break;
        case JamSection::Practice:
            pages.push_back({Tr("common.practiceTool"), section, {}});
            break;
        }
    }

    const auto isShown = [this](const Entry& entry) {
        return entry.section == mJamSection &&
               (entry.mode.empty() || entry.mode == sg::LoadSettings(mState.appSettings).mode);
    };
    const auto shown = std::find_if(pages.begin(), pages.end(), isShown);
    const std::string name = shown != pages.end() ? shown->name : std::string();
    PageBar bar;
    bar.lead.push_back(PageMenu(name, {}, name, [this, pages, isShown] {
        std::vector<MenuItem> items;

        for (const auto& page : pages)
        {
            items.push_back({page.name, isShown(page), false, [this, page] {
                                 if (mJamSection != page.section)
                                 {
                                     mJamSection = page.section;
                                     mJamScroll.reset(); // a section opens at its top
                                 }

                                 if (!page.mode.empty() && sg::LoadSettings(mState.appSettings).mode != page.mode)
                                 {
                                     ChangeScaleGuide([&page](sg::Settings& s) { s.mode = page.mode; });
                                 }

                                 Mark(kPage);
                             }});
        }

        return items;
    }));
    return bar;
}

void Shell::OpenScaleGuideNeckPanel(el::rect anchor)
{
    ShowPanel(anchor, kNeckPanel, [this](float width) {
        const auto settings = sg::LoadSettings(mState.appSettings);
        const auto& view = ScaleGuideView();
        const bool arpeggio = settings.mode == "arpeggio";
        std::vector<PanelPart> parts;

        // What the dots say. Order and Fingers number an arpeggio's run.
        std::vector<std::string> ids{"name", "interval", "degree"};
        std::vector<std::string> names{Tr("common.notes"), Tr("common.intervals"), Tr("common.degrees")};

        if (arpeggio)
        {
            ids.insert(ids.end(), {"order", "finger"});
            names.insert(names.end(), {Tr("common.order"), Tr("common.fingers")});
        }

        const auto dots = std::find(ids.begin(), ids.end(), settings.labels);
        parts.push_back(PanelChoices(width, Tr("common.dots"), names,
                                     dots == ids.end() ? 0 : static_cast<int>(dots - ids.begin()), [this, ids](int i) {
                                         KeepScaleGuide(
                                             [&](sg::Settings& s) { s.labels = ids[static_cast<std::size_t>(i)]; });
                                     }));

        if (arpeggio)
        {
            const std::vector<std::string> styles{"sweep", "two", "box"};
            const auto style = std::find(styles.begin(), styles.end(), settings.arpeggioStyle);
            parts.push_back(PanelChoices(
                width, Tr("common.style"), {Tr("common.sweep"), Tr("jam.2PerString"), Tr("common.box")},
                style == styles.end() ? 0 : static_cast<int>(style - styles.begin()), [this, styles](int i) {
                    ChangeScaleGuide([&](sg::Settings& s) { s.arpeggioStyle = styles[static_cast<std::size_t>(i)]; });
                }));

            // A box takes every string under the hand, so there is nothing to choose.
            const auto run = view.value("arpeggio", nlohmann::json::object());
            const auto choices = run.value("stringChoices", std::vector<int>{});

            if (settings.arpeggioStyle != "box" && !choices.empty())
            {
                std::vector<std::string> counts;

                for (const int choice : choices)
                {
                    counts.push_back(std::to_string(choice));
                }

                const auto chosen = std::find(choices.begin(), choices.end(), run.value("strings", 0));
                parts.push_back(PanelChoices(width, Tr("common.strings"), counts,
                                             chosen == choices.end() ? -1 : static_cast<int>(chosen - choices.begin()),
                                             [this, choices](int i) {
                                                 ChangeScaleGuide([&](sg::Settings& s) {
                                                     s.arpeggioStrings = choices[static_cast<std::size_t>(i)];
                                                 });
                                             }));
            }
        }

        if (settings.mode != "scale" && !settings.progression.empty() && !mScaleGuideDraft)
        {
            auto edit = std::make_shared<Button>(
                mTheme, Tr("scaleGuide.editTheProgression"),
                [this] {
                    CloseOverlay();
                    EditScaleGuideProgression();
                },
                Button::Style::Plain);
            edit->TextSize(metrics::kSmallText).MinWidth(120);
            parts.push_back(PanelRow(FixedHeight(30, edit)));
        }

        auto level = std::make_shared<LevelSlider>(mTheme, settings.playVolume);
        level->AccessName(Tr("common.playVolume"));
        level->onCommit = [this](int percent) { SetScaleGuideVolume(percent); };
        parts.push_back(PanelLegend(Tr("common.playVolume")));
        parts.push_back(PanelRow(FixedWidth(200, level)));

        // ── The instrument ──
        const auto picker = [this, width](const std::string& label, const std::string& text,
                                          std::function<std::vector<MenuItem>()> items) {
            auto field = std::make_shared<PickerField>(mTheme, mIcons);
            field->Set(text);
            field->AccessName(label);
            field->onClick = [this, b = field.get(), items = std::move(items)] {
                OpenDropdown(b->Bounds(), items(), std::max(200.0f, b->Bounds().width()));
            };
            auto name = std::make_shared<Text>(mTheme, label, 12.0f);
            name->Colour(mTheme.ModalText());
            return PanelPart{Row({FixedWidth(72, Middle(name)), FixedWidth(width - 72.0f, Middle(field))}), 32.0f};
        };
        const auto fretName = [](int fret) {
            return fret == 0 ? std::string(Tr("common.none")) : std::string(Tr("common.fret", {{"fretFrom", fret}}));
        };
        parts.push_back(picker(Tr("jam.tuning"), view["tuning"].value("name", ""), [this] {
            static const nlohmann::json catalog = guitarfx::music::ScaleGuideCatalogJson();
            const auto current = sg::LoadSettings(mState.appSettings).tuning;
            std::vector<MenuItem> items;
            std::string group;

            for (const auto& t : catalog["tunings"])
            {
                if (t.value("instrument", "") != group)
                {
                    group = t.value("instrument", "");
                    items.push_back({Upper(group), false, true, nullptr});
                }

                const auto id = t.value("id", "");
                items.push_back({t.value("name", ""), id == current, false,
                                 [this, id] { ChangeScaleGuide([id](sg::Settings& s) { s.tuning = id; }); }});
            }

            return items;
        }));
        parts.push_back(picker(Tr("common.capo"), fretName(settings.capo), [this, fretName] {
            const int current = sg::LoadSettings(mState.appSettings).capo;
            std::vector<MenuItem> items;

            for (int fret = 0; fret <= sg::kMaxCapo; ++fret)
            {
                items.push_back({fretName(fret), fret == current, false,
                                 [this, fret] { ChangeScaleGuide([fret](sg::Settings& s) { s.capo = fret; }); }});
            }

            return items;
        }));
        parts.push_back(PanelCheck(Tr("common.leftHanded"), settings.leftHanded, Tr("common.leftHanded"),
                                   [this] { KeepScaleGuide([](sg::Settings& s) { s.leftHanded = !s.leftHanded; }); }));
        parts.push_back(
            PanelCheck(Tr("jam.listenMarksTheWholeNeck"), settings.listenEverywhere, Tr("jam.listenMarksTheWholeNeck"),
                       [this] { KeepScaleGuide([](sg::Settings& s) { s.listenEverywhere = !s.listenEverywhere; }); }));
        return parts;
    });
}

void Shell::OpenRiffFiltersPanel(el::rect anchor)
{
    ShowPanel(anchor, kRiffFiltersPanel, [this](float width) {
        std::vector<PanelPart> parts;
        parts.push_back(PanelChoices(width, Tr("jam.show"),
                                     {Tr("common.all"), Tr("common.favourites"), Tr("common.unused")}, mRiffFilter,
                                     [this](int i) {
                                         mRiffFilter = i;
                                         Mark(kPage);
                                     }));
        parts.push_back(PanelRow(TagFilterButton(RiffTagFilter())));
        parts.push_back(PanelCheck(Tr("jam.useRiffPreset"),
                                   frame::BoolSetting(mState.appSettings, frame::kRiffUsePresetSetting, false),
                                   Tr("jam.playRiffsBackThroughThe"), [this] { ToggleRiffUsePreset(); }));
        return parts;
    });
}

void Shell::OpenPracticeProjectPanel(el::rect anchor)
{
    // Not built again while it is open: the name would lose the caret.
    ShowPanel(
        anchor, kPracticeProjectPanel,
        [this](float width) {
            std::vector<PanelPart> parts;
            parts.push_back({FramedField(mTheme, mPracticeNameField), 32.0f});

            const bool hasPreset = !mState.activePresetId.empty();
            auto withPreset = std::make_shared<CheckBox>(mTheme, Tr("common.preset"), 12.0f);
            withPreset->Set(mPracticeIncludePreset && hasPreset);
            withPreset->Enabled(hasPreset);
            withPreset->Tooltip(Tr("jam.alsoSaveTheCurrentlySelected"));
            withPreset->onClick = [this, box = withPreset.get()] {
                mPracticeIncludePreset = !mPracticeIncludePreset;
                box->Set(mPracticeIncludePreset);
                mSession.Repaint(*box);
                Mark(kPage);
            };
            parts.push_back({Row({Middle(withPreset), Stretch()}), metrics::Hit(26.0f, 34.0f)});

            const auto text = PracticeProjectHint();
            auto hint = std::make_shared<Paragraph>(mTheme, text, width, 11.0f);
            hint->Colour(mTheme.ModalTextMuted());
            const auto lines = WrapLines(MeasureCanvas(), text, Font(Weight::Regular).size(11.0f), width, 6);
            parts.push_back({hint, 16.0f * static_cast<float>(std::max<std::size_t>(1, lines.size()))});

            auto remove = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            remove->Size(84, 32).Label(Tr("common.delete"), 11.5f).Disabled(mPractice->SelectedProjectId().empty());
            remove->Tooltip(Tr("jam.deleteTheSelectedProject"));
            remove->onClick = [this] {
                CloseOverlay();
                DeletePracticeProject();
            };
            auto save = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
            save->Size(84, 32).Label(Tr("common.save"), 11.5f);
            // Save waits for a track and a name.
            mLive.Bind(
                save,
                [this, box = std::weak_ptr<el::basic_input_box>(mPracticeNameBox)] {
                    const auto b = box.lock();
                    const auto name = b ? b->get_utf8() : std::string();
                    return mPractice->HasAudio() && name.find_first_not_of(" \t") != std::string::npos;
                },
                [](IconButton& b, bool ready) { b.Disabled(!ready); });
            save->onClick = [this] {
                CloseOverlay();
                SavePracticeProject();
            };
            parts.push_back({Row({remove, Stretch(), save}), 32.0f});
            return parts;
        },
        false);
}
} // namespace nanoq::ui
