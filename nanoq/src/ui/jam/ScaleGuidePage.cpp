// The Scale Guide in Jam's Scales section (docs/plans/scale-guide.md), as the web UI draws it
// (ts/scaleGuide/panel.ts): Scales, Chords and Arpeggios, slim rows of controls (the tabs with
// Play and the instrument; what is showing; a progression's steps; position and dots), the neck,
// the chord boxes (a progression's voice-led strip) or an arpeggio's tab (a progression's whole, a
// bar for each chord), a summary and LISTEN. LISTEN has no switch: it is on whenever the section
// shows. At the compact size every control flows as one wrapping row, and the neck's strings close
// up so the whole neck fits a short window under them (css/compact/panels.css).
//
// The choices are the web UI's own app settings (uiclient/ScaleGuide.h), so either product opens
// where the other left off. The view model comes from the engine's music library directly, the
// same code that answers the web UI's scaleGuide message; Nano Q does no music theory itself.

#include "ui/shell/Shell.h"

#include "music/ScaleGuideView.h"
#include "ui/UiText.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/jam/ScaleGuideDraw.h"
#include "ui/widgets/TextDraw.h"
#include "uiclient/ScaleGuide.h"

#include <algorithm>
#include <cmath>

namespace nanoq::ui
{
namespace sg = guitarfx::uiclient::scaleguide;

namespace
{
/// The engine's id for a position being played, which sets it apart from a demo clip.
constexpr const char* kPlayedPosition = "scale-guide";

const nlohmann::json& Catalog()
{
    static const nlohmann::json catalog = guitarfx::music::ScaleGuideCatalogJson();
    return catalog;
}

// LISTEN's readout as the web's .sg-live states: a clean strum and a scale note in green, a
// missed tone or a note outside the scale in red, the prompt to play in plain text.
el::color ReadoutColour(const Theme& theme, ScaleGuideReadoutState state)
{
    return state == ScaleGuideReadoutState::Prompt  ? theme.Text()
           : state == ScaleGuideReadoutState::Wrong ? el::color(el::rgba(224, 103, 95, 255))
                                                    : theme.Success();
}

std::string NameOf(const nlohmann::json& list, const std::string& id)
{
    for (const auto& item : list)
    {
        if (item.value("id", "") == id)
        {
            return item.value("name", id);
        }
    }

    return id;
}

/// "bVII" as a chart writes it.
std::string Numeral(std::string token)
{
    if (!token.empty() && token[0] == 'b')
    {
        token.replace(0, 1, "\xE2\x99\xAD");
    }

    return token;
}

Ptr Label(const Theme& theme, const std::string& text)
{
    auto t = std::make_shared<Text>(theme, Upper(text), 10.0f, Weight::SemiBold);
    t->AccessHeading(2); // a section title, to a screen reader
    t->Colour(theme.TextMuted());
    return FixedHeight(16, t);
}
} // namespace

const nlohmann::json& Shell::ScaleGuideView()
{
    const auto settings = sg::LoadSettings(mState.appSettings);
    const auto progressions = sg::LoadProgressions(mState.appSettings);
    const auto* draft = mScaleGuideDraft ? &*mScaleGuideDraft : nullptr;
    const auto request =
        sg::ViewRequest(settings, progressions, mScaleGuideStep, mScaleGuidePrevious, mScaleGuideAnchor, draft);
    const auto key = request.dump();

    if (key == mScaleGuideViewKey && !mScaleGuideView.is_null())
    {
        return mScaleGuideView;
    }

    mScaleGuideView = guitarfx::music::BuildScaleGuideView(guitarfx::music::ParseScaleGuideRequest(request));
    mScaleGuideViewKey = key;

    if (const auto progression = mScaleGuideView.find("progression"); progression != mScaleGuideView.end())
    {
        mScaleGuideStep = progression->value("step", 0);
    }

    // A step led from the last shape lands on a shape of the engine's choosing: keep it chosen, so
    // the next build asks for it plainly. In a progression's arpeggios the choice kept is the anchor
    // chord's run, not the run of the chord showing, so stepping never moves the shapes.
    int position = mScaleGuideView.value("position", 0);

    if (const auto progression = mScaleGuideView.find("progression");
        progression != mScaleGuideView.end() && progression->contains("anchorPosition"))
    {
        position = progression->value("anchorPosition", 0);
        mScaleGuideAnchor = progression->value("anchorStep", 0);
    }

    if (!mScaleGuidePrevious.empty() || position != settings.position)
    {
        mScaleGuidePrevious.clear();
        auto chosen = settings;
        chosen.position = position;
        mSession.Commands().SetSetting(sg::kViewSetting, sg::SettingsJson(chosen));
        mScaleGuideViewKey =
            sg::ViewRequest(chosen, progressions, mScaleGuideStep, {}, mScaleGuideAnchor, draft).dump();
    }

    return mScaleGuideView;
}

std::string Shell::ScaleGuideSignature() const
{
    const auto settings = mState.appSettings.find(sg::kViewSetting);
    const auto progressions = mState.appSettings.find(sg::kProgressionsSetting);
    return (settings != mState.appSettings.end() ? settings->dump() : std::string()) + "|" +
           (progressions != mState.appSettings.end() ? progressions->dump() : std::string()) + "|" +
           std::to_string(mScaleGuideStep) + "|" + std::to_string(mScaleGuideAnchor) + "|" +
           std::to_string(mScaleGuidePrevious.size()) + (ScaleGuidePlaying() ? "|playing" : "") +
           (mScaleGuideListening ? "|listening" : "") + (mScaleGuideHeard.hasKey ? "|heardKey" : "") +
           (mScaleGuideHeard.hasChord ? "|heardChord" : "") + "|" + std::to_string(mScaleGuideRound) +
           // A draft's chords and id, not its name: typing the name never rebuilds the page.
           (mScaleGuideDraft ? "|draft" + mScaleGuideDraft->id + "|" + std::to_string(mScaleGuideDraftDegree) +
                                   mScaleGuideDraftQuality + "|" + nlohmann::json(mScaleGuideDraft->chords).dump()
                             : std::string());
}

bool Shell::ScaleGuidePlaying() const
{
    return mState.demo.playing && mState.demo.previewId == kPlayedPosition;
}

void Shell::ChangeScaleGuide(const std::function<void(sg::Settings&)>& edit)
{
    // What is sounding is no longer what is showing.
    if (ScaleGuidePlaying())
    {
        mSession.Commands().StopScaleGuide();
    }

    const auto before = sg::LoadSettings(mState.appSettings);
    auto next = before;
    edit(next);

    // A new scale, chord, progression, tuning or mode starts on the whole neck and its first step;
    // arpeggios on their first run, since a run is what that tab shows.
    if (next.mode != before.mode || next.scale != before.scale || next.chord != before.chord ||
        next.progression != before.progression || next.tuning != before.tuning ||
        next.arpeggioStyle != before.arpeggioStyle || next.arpeggioStrings != before.arpeggioStrings)
    {
        next.position = next.position != before.position ? next.position : next.mode == "arpeggio" ? 1 : 0;
        mScaleGuideStep = 0;
        mScaleGuideAnchor = 0;
        mScaleGuideRound = 1;
        mScaleGuideClean = 0;
    }

    // A draft is dropped for another tab or progression, as the web's.
    if (next.mode != before.mode || next.progression != before.progression)
    {
        mScaleGuideDraft.reset();
    }

    mSession.Commands().SetSetting(sg::kViewSetting, sg::SettingsJson(next));
    Mark(kPage);
}

bool Shell::ScaleGuideArrow(bool forward)
{
    // The arrow keys step a progression, unless a field, overlay, dropdown, or flyout has them.
    if (mPage != Page::Jam || mJamSection != JamSection::Scales || mOverlay || mDropdown || mThemeFlyout ||
        mScaleGuideDraft || !mScaleGuideView.contains("progression"))
    {
        return false;
    }

    ScaleGuideStep(mScaleGuideStep + (forward ? 1 : -1));
    return true;
}

void Shell::StartScaleGuideDraft(sg::UserProgression draft)
{
    if (ScaleGuidePlaying())
    {
        mSession.Commands().StopScaleGuide();
    }

    if (!mScaleGuideDraftName)
    {
        auto [element, box] = el::input_box(Tr("common.myProgression"), Font(Weight::Regular), 1.0f);
        mScaleGuideDraftName = box;
        mScaleGuideDraftNameField = el::share(std::move(element));
        mScaleGuideDraftName->on_text = [this](std::string_view text) {
            // At most 40 characters, as the web UI's maxlength: cut between characters, never
            // inside one, and the box shows what is kept.
            constexpr std::size_t kMaxCharacters = 40;
            std::size_t end = 0;

            for (std::size_t count = 0; end < text.size() && count < kMaxCharacters; ++count)
            {
                ++end;

                while (end < text.size() && (static_cast<unsigned char>(text[end]) & 0xC0) == 0x80)
                {
                    ++end;
                }
            }

            const std::string kept(text.substr(0, end));

            if (end < text.size() && mScaleGuideDraftName)
            {
                mScaleGuideDraftName->set_text(kept);
            }

            if (mScaleGuideDraft)
            {
                mScaleGuideDraft->name = kept;
            }
        };
    }

    mScaleGuideDraftName->set_text(draft.name);
    mScaleGuideDraft = std::move(draft);
    mScaleGuideStep = 0;
    mScaleGuidePrevious.clear();
    Mark(kPage);
}

Ptr Shell::BuildScaleGuideEditor()
{
    // The web's progression editor (.sg-editor): the name, the chords as pills to take out, a
    // degree and a quality to add one, and Save, Cancel and (for one already saved) Delete.
    auto& draft = *mScaleGuideDraft;
    const auto settings = sg::LoadSettings(mState.appSettings);
    const auto& catalog = Catalog();
    const auto label = [this](const std::string& text) { return Label(mTheme, text); };
    std::vector<Ptr> pills;

    if (draft.chords.empty())
    {
        auto none = std::make_shared<Text>(mTheme, Tr("scaleGuide.addChordsBelow"), 12.0f);
        none->Colour(mTheme.TextMuted());
        pills.push_back(Middle(none));
    }

    const auto chords = mScaleGuideView.contains("progression")
                            ? mScaleGuideView["progression"].value("chords", nlohmann::json::array())
                            : nlohmann::json::array();

    for (std::size_t i = 0; i < draft.chords.size(); ++i)
    {
        const auto numeral = sg::DisplayNumeral(draft.chords[i]);
        const auto name = i < chords.size() ? chords[i].value("name", numeral) : numeral;
        auto pill = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        const auto text = numeral + "  " + name + "  \xC3\x97";
        pill->Size(std::max(64.0f, 8.0f * static_cast<float>(text.size()) + 12.0f), 32).Label(text, 12.0f);
        pill->AccessName(Tr("common.remove2", {{"label", name}}));
        pill->Tooltip(Tr("common.remove2", {{"label", name}}));
        pill->onClick = [this, i] {
            if (mScaleGuideDraft && i < mScaleGuideDraft->chords.size())
            {
                mScaleGuideDraft->chords.erase(mScaleGuideDraft->chords.begin() + static_cast<std::ptrdiff_t>(i));
                mScaleGuideStep =
                    std::min(mScaleGuideStep, std::max(0, static_cast<int>(mScaleGuideDraft->chords.size()) - 1));
                Mark(kPage);
            }
        };
        pills.push_back(pill);
        pills.push_back(HGap(6));
    }

    pills.push_back(Stretch());

    // Add a chord: a degree (with the note it lands on in this key) and a quality.
    const auto keys = catalog["keys"];
    const auto degreeText = [keys, key = settings.key](int offset) {
        return sg::DisplayNumeral(sg::kDegreeNumerals[static_cast<std::size_t>(offset)]) + " \xC2\xB7 " +
               keys[static_cast<std::size_t>((key + offset) % 12)].get<std::string>();
    };
    auto degree = std::make_shared<PickerField>(mTheme, mIcons);
    degree->Set(degreeText(mScaleGuideDraftDegree));
    degree->AccessName(Tr("common.degree"));
    degree->onClick = [this, weak = std::weak_ptr<PickerField>(degree), degreeText] {
        const auto degree = weak.lock();

        if (!degree)
        {
            return;
        }

        std::vector<MenuItem> items;

        for (int offset = 0; offset < 12; ++offset)
        {
            items.push_back({degreeText(offset), offset == mScaleGuideDraftDegree, false, [this, offset] {
                                 mScaleGuideDraftDegree = offset;
                                 Mark(kPage);
                             }});
        }

        OpenDropdown(degree->Bounds(), std::move(items), 150.0f);
    };
    auto quality = std::make_shared<PickerField>(mTheme, mIcons);
    quality->Set(NameOf(catalog["chords"], mScaleGuideDraftQuality));
    quality->AccessName(Tr("common.quality"));
    quality->onClick = [this, weak = std::weak_ptr<PickerField>(quality)] {
        const auto quality = weak.lock();

        if (!quality)
        {
            return;
        }

        std::vector<MenuItem> items;

        for (const auto& c : Catalog()["chords"])
        {
            const auto id = c.value("id", "");
            items.push_back({c.value("name", ""), id == mScaleGuideDraftQuality, false, [this, id] {
                                 mScaleGuideDraftQuality = id;
                                 Mark(kPage);
                             }});
        }

        OpenDropdown(quality->Bounds(), std::move(items), 200.0f);
    };
    const auto button = [this](const std::string& text, IconButton::Look look, float width) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, "", look);
        b->Size(width, 32).Label(text, 12.0f);
        return b;
    };
    auto add = button(Tr("common.add"), IconButton::Look::Boxed, 64);
    add->Disabled(static_cast<int>(draft.chords.size()) >= sg::kMaxProgressionChords);
    add->onClick = [this] {
        if (mScaleGuideDraft && static_cast<int>(mScaleGuideDraft->chords.size()) < sg::kMaxProgressionChords)
        {
            mScaleGuideDraft->chords.push_back(sg::RomanToken(mScaleGuideDraftDegree, mScaleGuideDraftQuality));
            mScaleGuideStep = static_cast<int>(mScaleGuideDraft->chords.size()) - 1;
            Mark(kPage);
        }
    };
    auto save = button(Tr("common.save"), IconButton::Look::Accent, 80);
    save->Disabled(draft.chords.empty());
    save->onClick = [this] {
        if (!mScaleGuideDraft || mScaleGuideDraft->chords.empty())
        {
            return;
        }

        auto list = sg::LoadProgressions(mState.appSettings);
        auto saved = *mScaleGuideDraft;
        saved.id = saved.id.empty() ? sg::NewProgressionId(list) : saved.id;
        const auto first = saved.name.find_first_not_of(" \t");
        saved.name = first == std::string::npos
                         ? std::string(Tr("common.myProgression"))
                         : saved.name.substr(first, saved.name.find_last_not_of(" \t") - first + 1);
        const auto at = std::find_if(list.begin(), list.end(), [&](const auto& p) { return p.id == saved.id; });

        if (at != list.end())
        {
            *at = saved;
        }
        else
        {
            list.push_back(saved);
        }

        mSession.Commands().SetSetting(sg::kProgressionsSetting, sg::ProgressionsJson(list));
        mScaleGuideDraft.reset();
        ChangeScaleGuide([id = saved.id](sg::Settings& s) { s.progression = "u:" + id; });
    };
    auto cancel = button(Tr("common.cancel"), IconButton::Look::Boxed, 80);
    cancel->onClick = [this] {
        mScaleGuideDraft.reset();
        mScaleGuideStep = 0;
        Mark(kPage);
    };
    std::vector<Ptr> actions{save, HGap(6), cancel};

    if (!draft.id.empty())
    {
        auto remove = button(Tr("common.delete"), IconButton::Look::Boxed, 80);
        remove->Ink(mTheme.Error());
        remove->onClick = [this, id = draft.id] {
            auto list = sg::LoadProgressions(mState.appSettings);
            std::erase_if(list, [&](const auto& p) { return p.id == id; });
            mSession.Commands().SetSetting(sg::kProgressionsSetting, sg::ProgressionsJson(list));
            mScaleGuideDraft.reset();
            ChangeScaleGuide([](sg::Settings& s) { s.progression.clear(); });
        };
        actions.push_back(HGap(6));
        actions.push_back(remove);
    }

    actions.push_back(Stretch());

    return Rounded(mTheme.ScaleGuide().surface, 12.0f,
                   Pad(14, 12, 14, 12,
                       Col({label(Tr("common.name")), VGap(4),
                            FixedHeight(34, FixedWidth(320, Rounded(mTheme.Tertiary(), 8.0f,
                                                                    Pad(4, 0, 4, 0, mScaleGuideDraftNameField)))),
                            VGap(10), label(Tr("common.chords")), VGap(4), FixedHeight(32, HScroll(Row(pills))),
                            VGap(10), label(Tr("jam.addAChord")), VGap(4),
                            FixedHeight(32, Row({FixedWidth(130, Middle(degree)), HGap(6),
                                                 FixedWidth(180, Middle(quality)), HGap(6), add, Stretch()})),
                            VGap(12), FixedHeight(32, Row(actions))})));
}

void Shell::ScaleGuideStep(int index, std::vector<int> fromFrets)
{
    const auto progression = mScaleGuideView.find("progression");

    if (progression == mScaleGuideView.end())
    {
        return;
    }

    const int count = static_cast<int>(progression->value("chords", nlohmann::json::array()).size());

    if (count == 0)
    {
        return;
    }

    // The next chord takes the shape nearest the one showing (or the strip's own, when given).
    if (fromFrets.empty())
    {
        const int position = mScaleGuideView.value("position", 0);
        const auto shapes = mScaleGuideView.value("shapes", nlohmann::json::array());

        if (position > 0 && position <= static_cast<int>(shapes.size()))
        {
            fromFrets = ReadGuideShape(shapes[static_cast<std::size_t>(position - 1)]).frets;
        }
    }

    mScaleGuidePrevious = std::move(fromFrets);
    mScaleGuideStep = ((index % count) + count) % count;
    Mark(kPage);
}

void Shell::KeepScaleGuide(const std::function<void(sg::Settings&)>& edit)
{
    auto next = sg::LoadSettings(mState.appSettings);
    edit(next);
    mSession.Commands().SetSetting(sg::kViewSetting, sg::SettingsJson(next));
    Mark(kPage);
}

void Shell::SetScaleGuideVolume(int percent)
{
    mSession.Commands().SetScaleGuideVolume(percent / 100.0);
    KeepScaleGuide([percent](sg::Settings& s) { s.playVolume = percent; });
}

void Shell::EditScaleGuideProgression()
{
    const auto chosen = sg::LoadSettings(mState.appSettings).progression;

    // A built-in is never changed, so editing one writes the player a copy.
    if (chosen.rfind("b:", 0) == 0)
    {
        for (const auto& p : Catalog()["progressions"])
        {
            if (p.value("id", "") == chosen.substr(2))
            {
                StartScaleGuideDraft({"", Tr("scaleGuide.copyOf", {{"name", p.value("name", "")}}),
                                      sg::NumeralTokens(p.value("numerals", std::vector<std::string>{}))});
            }
        }

        return;
    }

    for (const auto& p : sg::LoadProgressions(mState.appSettings))
    {
        if ("u:" + p.id == chosen)
        {
            StartScaleGuideDraft(p);
            return;
        }
    }
}

Ptr Shell::BuildScaleGuide(float width, PageBar* bar)
{
    const auto settings = sg::LoadSettings(mState.appSettings);
    const auto progressions = sg::LoadProgressions(mState.appSettings);
    const auto& view = ScaleGuideView();
    const auto& catalog = Catalog();
    const bool chordMode = settings.mode == "chord";
    const bool arpeggioMode = settings.mode == "arpeggio";
    const bool chordInfo = chordMode || arpeggioMode;
    // Chords and Arpeggios take one chord on a root, or a progression in a key.
    const bool rootKey = chordInfo && settings.progression.empty();
    const auto model = ReadGuideModel(view);
    const auto progression = view.find("progression") != view.end() ? view["progression"] : nlohmann::json();
    const auto wholeRun = arpeggioMode ? ReadGuideProgressionRun(view) : std::nullopt;
    // The compact frame: the pickers say what they are by what they show, as the web UI's do (their
    // names stay for a screen reader), and the controls flow as one wrapping row (`flow`).
    const bool compact = !mWide;
    // Upright, what goes side by side elsewhere goes one under the other.
    const bool stacked = bar != nullptr && width < 480.0f;
    std::vector<std::pair<Ptr, float>> flow;

    // ── Tabs, LISTEN's readout, then Play, its volume and the instrument ──
    const float modeWidth = compact ? 72.0f : 80.0f;
    auto mode = std::make_shared<Segmented>(
        mTheme, std::vector<std::string>{Tr("common.scales"), Tr("common.chords"), Tr("common.arpeggios")}, modeWidth);
    mode->AccessName(Tr("jam.scalesChordsOrArpeggios"));
    mode->Select(arpeggioMode ? 2 : chordMode ? 1 : 0);
    mode->onSelect = [this](int index) {
        ChangeScaleGuide([index](sg::Settings& s) {
            s.mode = index == 2 ? "arpeggio" : index == 1 ? "chord" : "scale";
        });
    };
    auto live = std::make_shared<Text>(mTheme, mScaleGuideReadout, 13.0f, Weight::SemiBold);
    live->Colour(ReadoutColour(mTheme, mScaleGuideReadoutState)).Alignment(Text::Align::Right);
    mScaleGuideLive = live;

    // ── Pickers, each with its label beside it ──
    const auto picker = [this](const std::string& text, const std::string& name) {
        auto p = std::make_shared<PickerField>(mTheme, mIcons);
        p->Set(text);
        p->AccessName(name);
        return p;
    };
    const auto labelWidth = [](const std::string& label) { return 8.0f * static_cast<float>(label.size()) + 6.0f; };
    const auto field = [this, labelWidth, compact](const std::string& label, Ptr control, float width) -> Ptr {
        if (compact)
        {
            return FixedWidth(width, Middle(control));
        }

        return FixedWidth(labelWidth(label) + 8.0f + width,
                          Row({FixedWidth(labelWidth(label), Middle(Label(mTheme, label))), HGap(8),
                               FixedWidth(width, Middle(control))}));
    };
    const auto fieldWidth = [labelWidth, compact](const std::string& label, float width) {
        return compact ? width : labelWidth(label) + 8.0f + width;
    };
    const auto keep = [this](const std::function<void(sg::Settings&)>& edit) { KeepScaleGuide(edit); };
    const auto keys = catalog["keys"];
    auto key = picker(keys[static_cast<std::size_t>(settings.key)].get<std::string>(),
                      rootKey ? Tr("common.root") : Tr("common.key"));
    key->onClick = [this, weak = std::weak_ptr<PickerField>(key), keys] {
        const auto key = weak.lock();

        if (!key)
        {
            return;
        }

        std::vector<MenuItem> items;

        for (int pc = 0; pc < 12; ++pc)
        {
            items.push_back({keys[static_cast<std::size_t>(pc)].get<std::string>(),
                             pc == sg::LoadSettings(mState.appSettings).key, false,
                             [this, pc] { ChangeScaleGuide([pc](sg::Settings& s) { s.key = pc; }); }});
        }

        OpenDropdown(key->Bounds(), std::move(items), 160.0f);
    };

    if (bar != nullptr)
    {
        bar->find.push_back(FixedWidth(62, Middle(key)));
    }

    const auto chordPicker = [&] {
        auto chord = picker(NameOf(catalog["chords"], settings.chord), Tr("common.chord"));
        chord->onClick = [this, weak = std::weak_ptr<PickerField>(chord)] {
            const auto chord = weak.lock();

            if (!chord)
            {
                return;
            }

            std::vector<MenuItem> items;
            const auto current = sg::LoadSettings(mState.appSettings).chord;

            for (const auto& c : Catalog()["chords"])
            {
                const auto id = c.value("id", "");
                items.push_back({c.value("name", ""), id == current, false,
                                 [this, id] { ChangeScaleGuide([id](sg::Settings& s) { s.chord = id; }); }});
            }

            OpenDropdown(chord->Bounds(), std::move(items), 200.0f);
        };

        if (bar != nullptr)
        {
            bar->find.push_back(WidthRange(64.0f, 150.0f, Middle(chord)));
        }

        return field(Tr("common.chord"), chord, 150.0f);
    };

    // What is showing: a scale, or for Chords and Arpeggios one chord or a progression in the key.
    const auto keyField = field(rootKey ? Tr("common.root") : Tr("common.key"), key, compact ? 72.0f : 84.0f);
    std::vector<Ptr> what = {keyField, HGap(16)};
    flow.push_back({keyField, fieldWidth(rootKey ? Tr("common.root") : Tr("common.key"), 72.0f)});

    if (!chordMode && !arpeggioMode)
    {
        auto scale = picker(NameOf(catalog["scales"], settings.scale), Tr("common.scale"));
        scale->onClick = [this, weak = std::weak_ptr<PickerField>(scale)] {
            const auto scale = weak.lock();

            if (!scale)
            {
                return;
            }

            // One column a group, as the web UI's grouped list.
            std::vector<std::vector<MenuItem>> columns;
            std::string group;
            const auto current = sg::LoadSettings(mState.appSettings).scale;

            for (const auto& s : Catalog()["scales"])
            {
                if (s.value("group", "") != group)
                {
                    group = s.value("group", "");

                    if (columns.empty() || columns.back().size() > 14)
                    {
                        columns.emplace_back();
                    }

                    columns.back().push_back({Upper(group), false, true, nullptr});
                }

                const auto id = s.value("id", "");
                columns.back().push_back({s.value("name", ""), id == current, false,
                                          [this, id] { ChangeScaleGuide([id](sg::Settings& st) { st.scale = id; }); }});
            }

            if (PhoneUpright())
            {
                // No room for them side by side.
                std::vector<MenuItem> all;

                for (auto& column : columns)
                {
                    all.insert(all.end(), std::make_move_iterator(column.begin()),
                               std::make_move_iterator(column.end()));
                }

                OpenDropdown(scale->Bounds(), std::move(all), 210.0f);
                return;
            }

            OpenDropdownColumns(scale->Bounds(), std::move(columns), 210.0f);
        };

        if (bar != nullptr)
        {
            bar->find.push_back(WidthRange(90.0f, el::full_extent, Middle(scale)));
        }

        auto scaleField = field(Tr("common.scale"), scale, compact ? 200.0f : 220.0f);
        what.push_back(scaleField);
        flow.push_back({scaleField, fieldWidth(Tr("common.scale"), 200.0f)});
    }
    else
    {
        std::string playing = Tr("scaleGuide.oneChord");

        if (mScaleGuideDraft)
        {
            playing =
                mScaleGuideDraft->name.empty() ? std::string(Tr("scaleGuide.newProgression")) : mScaleGuideDraft->name;
        }
        else if (settings.progression.rfind("b:", 0) == 0)
        {
            playing = NameOf(catalog["progressions"], settings.progression.substr(2));
        }
        else if (settings.progression.rfind("u:", 0) == 0)
        {
            const auto id = settings.progression.substr(2);
            const auto own =
                std::find_if(progressions.begin(), progressions.end(), [&](const auto& p) { return p.id == id; });
            playing = own != progressions.end() ? own->name : playing;
        }

        auto play = picker(playing, Tr("common.play"));
        play->onClick = [this, weak = std::weak_ptr<PickerField>(play)] {
            const auto play = weak.lock();

            if (!play)
            {
                return;
            }

            const auto current = sg::LoadSettings(mState.appSettings).progression;
            const auto choose = [this](std::string value) {
                return [this, value] { ChangeScaleGuide([value](sg::Settings& s) { s.progression = value; }); };
            };
            std::vector<MenuItem> items;
            items.push_back({Tr("scaleGuide.oneChord"), current.empty(), false, choose("")});
            items.push_back({TrUpper("scaleGuide.progressionsLabel"), false, true, nullptr});

            for (const auto& p : Catalog()["progressions"])
            {
                const auto id = "b:" + p.value("id", "");
                std::string numerals;

                for (const auto& n : p["numerals"])
                {
                    numerals += (numerals.empty() ? "" : " ") + n.get<std::string>();
                }

                MenuItem item{p.value("name", ""), id == current, false, choose(id)};
                item.subtitle = numerals;
                items.push_back(std::move(item));
            }

            const auto mine = sg::LoadProgressions(mState.appSettings);

            if (!mine.empty())
            {
                items.push_back({TrUpper("scaleGuide.savedProgressions"), false, true, nullptr});

                for (const auto& p : mine)
                {
                    items.push_back({p.name, "u:" + p.id == current, false, choose("u:" + p.id)});
                }
            }

            items.push_back({Tr("scaleGuide.writeAProgression"), false, false, [this] { StartScaleGuideDraft({}); }});
            OpenDropdown(play->Bounds(), std::move(items), 300.0f);
        };

        if (bar != nullptr)
        {
            bar->find.push_back(WidthRange(70.0f, el::full_extent, Middle(play)));
        }

        auto playField = field(Tr("common.play"), play, compact ? 200.0f : 220.0f);
        what.push_back(playField);
        flow.push_back({playField, fieldWidth(Tr("common.play"), 200.0f)});

        if (!settings.progression.empty() && !mScaleGuideDraft)
        {
            auto edit = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            edit->Size(56, 30).Label(Tr("common.edit"), 11.0f);
            edit->AccessName(Tr("scaleGuide.editTheProgression"));
            edit->onClick = [this] { EditScaleGuideProgression(); };
            what.push_back(HGap(6));
            what.push_back(Middle(edit));
            flow.push_back({Middle(edit), 56.0f});
        }

        if (settings.progression.empty() && !mScaleGuideDraft)
        {
            auto chordField = chordPicker();
            what.push_back(HGap(16));
            what.push_back(chordField);
            flow.push_back({chordField, fieldWidth(Tr("common.chord"), 150.0f)});
        }
    }

    what.push_back(Stretch());

    // The instrument: tuning, capo and hand are chosen once and then left alone, so they sit behind
    // one button that says what is set, with how LISTEN marks the neck.
    std::string instrumentText = view["tuning"].value("name", "");

    if (settings.capo > 0)
    {
        instrumentText += Tr("scaleGuide.capo2", {{"capo", settings.capo}});
    }

    if (settings.leftHanded)
    {
        instrumentText += Tr("scaleGuide.leftHanded");
    }

    auto instrument = picker(instrumentText, Tr("jam.instrumentTuningCapoAndHand"));
    instrument->onClick = [this, weak = std::weak_ptr<PickerField>(instrument), keep] {
        const auto instrument = weak.lock();

        if (!instrument)
        {
            return;
        }

        const auto current = sg::LoadSettings(mState.appSettings);
        std::vector<std::vector<MenuItem>> columns(3);
        std::string group;

        for (const auto& t : Catalog()["tunings"])
        {
            if (t.value("instrument", "") != group)
            {
                group = t.value("instrument", "");
                columns[0].push_back({Upper(group), false, true, nullptr});
            }

            const auto id = t.value("id", "");
            columns[0].push_back({t.value("name", ""), id == current.tuning, false,
                                  [this, id] { ChangeScaleGuide([id](sg::Settings& s) { s.tuning = id; }); }});
        }

        columns[1].push_back({TrUpper("common.capo"), false, true, nullptr});

        for (int fret = 0; fret <= sg::kMaxCapo; ++fret)
        {
            columns[1].push_back({fret == 0 ? Tr("common.none") : Tr("common.fret", {{"fretFrom", fret}}),
                                  fret == current.capo, false,
                                  [this, fret] { ChangeScaleGuide([fret](sg::Settings& s) { s.capo = fret; }); }});
        }

        columns[2].push_back({Tr("common.view"), false, true, nullptr});
        columns[2].push_back({Tr("common.leftHanded"), current.leftHanded, false,
                              [keep] { keep([](sg::Settings& s) { s.leftHanded = !s.leftHanded; }); }});
        columns[2].push_back({Tr("jam.listenMarksTheWholeNeck"), current.listenEverywhere, false,
                              [keep] { keep([](sg::Settings& s) { s.listenEverywhere = !s.listenEverywhere; }); }});
        OpenDropdownColumns(instrument->Bounds(), std::move(columns), 230.0f);
    };

    // ── On the neck: position or shape, and what the dots say ──
    // Order and Fingers number an arpeggio's run; the other tabs have no use for them.
    std::vector<std::string> labelIds{"name", "interval", "degree"};
    std::vector<std::string> labelNames{Tr("common.notes"), Tr("common.intervals"), Tr("common.degrees")};

    if (arpeggioMode)
    {
        labelIds.insert(labelIds.end(), {"order", "finger"});
        labelNames.insert(labelNames.end(), {Tr("common.order"), Tr("common.fingers")});
    }

    const float labelSegment = arpeggioMode ? 68.0f : 76.0f;
    auto labels = std::make_shared<Segmented>(mTheme, labelNames, labelSegment);
    labels->AccessName(Tr("common.dots"));

    if (arpeggioMode)
    {
        labels->Tooltip(3, Tr("jam.theOrderTheRunPlays")).Tooltip(4, Tr("jam.whichFingerPlaysEachNote"));
    }

    const auto chosenLabels = std::find(labelIds.begin(), labelIds.end(), settings.labels);
    labels->Select(chosenLabels == labelIds.end() ? 0 : static_cast<int>(chosenLabels - labelIds.begin()));
    labels->onSelect = [keep, labelIds](int index) {
        keep([&](sg::Settings& s) { s.labels = labelIds[static_cast<std::size_t>(index)]; });
    };
    std::vector<std::string> positionNames{Tr("common.all")};
    const auto count = chordMode      ? model.shapes.size()
                       : arpeggioMode ? model.runs.size()
                                      : view.value("positions", nlohmann::json::array()).size();

    for (std::size_t i = 1; i <= count; ++i)
    {
        const auto hint = chordMode      ? model.shapes[i - 1].caged
                          : arpeggioMode ? model.runs[i - 1].start
                                         : std::string();
        positionNames.push_back(std::to_string(i) + (hint.empty() ? "" : " " + hint));
    }

    if (bar != nullptr)
    {
        const std::string what = chordMode ? Tr("common.shape") : Tr("common.position");
        const auto shown = static_cast<std::size_t>(std::clamp(model.position, 0, static_cast<int>(count)));
        // "All" alone would not say of what.
        std::string text = what + (shown == 0 ? ": " + positionNames[0] : " " + positionNames[shown]);

        if (const auto space = shown == 0 ? std::string::npos : text.find(' ', what.size() + 1);
            space != std::string::npos)
        {
            text.replace(space, 1, " \xC2\xB7 "); // "1 5" as "1 · 5"
        }

        bar->find.push_back(BarSelect(
            text,
            [this, positionNames, shown](el::rect anchor) {
                std::vector<MenuItem> items;

                for (std::size_t i = 0; i < positionNames.size(); ++i)
                {
                    items.push_back({positionNames[i], i == shown, false, [this, i] {
                                         mScaleGuideAnchor = mScaleGuideStep;
                                         ChangeScaleGuide([i](sg::Settings& s) { s.position = static_cast<int>(i); });
                                     }});
                }

                OpenDropdown(anchor, std::move(items), 130.0f);
            },
            what));
    }

    const float positionSegment = chordMode || arpeggioMode ? 44.0f : compact ? 32.0f : 36.0f;
    auto positions = std::make_shared<Segmented>(mTheme, positionNames, positionSegment);
    positions->AccessName(chordMode ? Tr("common.shape") : Tr("common.position"));
    positions->Select(model.position);
    positions->onSelect = [this](int index) {
        // In a progression's arpeggios the run chosen is this chord's: the others follow from it.
        mScaleGuideAnchor = mScaleGuideStep;
        ChangeScaleGuide([index](sg::Settings& s) { s.position = index; });
    };
    // Every play control stops whatever is sounding; otherwise each sounds its own thing, from the
    // request this view was drawn from, so what sounds is what shows.
    const bool playing = ScaleGuidePlaying();
    const auto volume = [this] { return sg::LoadSettings(mState.appSettings).playVolume / 100.0; };
    const auto togglePlay = [this, volume](bool scaleExample) {
        if (ScaleGuidePlaying())
        {
            mSession.Commands().StopScaleGuide();
        }
        else if (scaleExample)
        {
            mSession.Commands().PlayScaleExample(nlohmann::json::parse(mScaleGuideViewKey), volume());
        }
        else
        {
            mSession.Commands().PlayScaleGuide(nlohmann::json::parse(mScaleGuideViewKey), volume());
        }
    };
    const auto playButton = [&, togglePlay] {
        auto button = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);

        // Compact, its glyph alone (still named for a screen reader).
        if (compact)
        {
            button->Size(40, 30).Label(playing ? "\xE2\x96\xA0" : "\xE2\x96\xB6", 11.0f).Lit(playing);
        }
        else
        {
            button->Size(84, 30).Label(playing ? "\xE2\x96\xA0 Stop" : "\xE2\x96\xB6 Play", 11.0f).Lit(playing);
        }

        // A progression's arpeggios play whole, whatever the position.
        const bool nothingChosen = model.position == 0 && !wholeRun;
        button->Disabled(nothingChosen);
        button->AccessName(playing ? Tr("common.stop") : Tr("common.play"));
        button->Tooltip(nothingChosen ? Tr("scaleGuide.pickAPositionToHear") : Tr("scaleGuide.hearItPlayedThroughThe"));
        button->onClick = [togglePlay] { togglePlay(false); };
        return button;
    };
    // A chord box strums its shape: the request only says which strings there are.
    const auto strum = [this, volume](const std::vector<int>& frets) {
        mSession.Commands().PlayScaleGuideChord(nlohmann::json::parse(mScaleGuideViewKey), frets, volume());
    };
    auto play = playButton();

    // How loud Play's guitar is going into the preset, like its volume knob: the web's range.
    auto level = std::make_shared<LevelSlider>(mTheme, settings.playVolume);
    level->onCommit = [this](int percent) { SetScaleGuideVolume(percent); };
    auto instrumentTip = instrument;
    instrumentTip->Tooltip(Tr("jam.instrumentTuningCapoAndHand"));

    if (bar != nullptr)
    {
        auto sound = BarIcon(playing ? "ui-stop" : "ui-play", playing ? Tr("common.stop") : Tr("common.play"));
        const bool nothingChosen = model.position == 0 && !wholeRun;
        sound->Lit(playing).Disabled(nothingChosen);
        sound->Tooltip(nothingChosen ? Tr("scaleGuide.pickAPositionToHear") : Tr("scaleGuide.hearItPlayedThroughThe"));
        sound->onClick = [togglePlay] { togglePlay(false); };
        auto guitar = BarIcon("guitar", Tr("jam.instrumentTuningCapoAndHand"));
        guitar->onClick = [this, b = guitar.get()] { OpenScaleGuideNeckPanel(b->Bounds()); };
        bar->tail = {sound, guitar};
    }

    const float playWidth = compact ? 40.0f : 84.0f;
    const float levelWidth = compact ? 72.0f : 96.0f;
    const float instrumentWidth = compact ? 130.0f : width >= 1000.0f ? 240.0f : 180.0f;
    const float actionsWidth = playWidth + 6.0f + levelWidth + 6.0f + instrumentWidth;
    const auto actions = FixedWidth(actionsWidth, Row({Middle(play), HGap(6), FixedWidth(levelWidth, Middle(level)),
                                                       HGap(6), FixedWidth(instrumentWidth, Middle(instrument))}));
    std::vector<Ptr> controls;

    if (!compact)
    {
        // Narrow, the actions take a row of their own under the tabs.
        if (width >= 820.0f)
        {
            controls.push_back(
                Row({Middle(mode), HGap(12), Stretch(Middle(FixedHeight(20, live))), HGap(12), actions}));
        }
        else
        {
            controls.push_back(Row({Middle(mode), HGap(12), Stretch(Middle(FixedHeight(20, live)))}));
            controls.push_back(VGap(8));
            controls.push_back(Row({Stretch(), actions}));
        }

        controls.push_back(VGap(10));
        controls.push_back(Row(what));
    }

    // ── An arpeggio's style and strings ──
    if (arpeggioMode)
    {
        const std::vector<std::string> styleIds{"sweep", "two", "box"};
        auto style = std::make_shared<Segmented>(
            mTheme, std::vector<std::string>{Tr("common.sweep"), "2 per string", Tr("common.box")}, 84.0f);
        style->AccessName(Tr("common.style"));
        style->Tooltip(0, Tr("jam.onePickStrokeAcrossThe"))
            .Tooltip(1, Tr("jam.twoNotesOnEveryString"))
            .Tooltip(2, Tr("jam.everyChordToneInOne"));
        style->Select(settings.arpeggioStyle == "two" ? 1 : settings.arpeggioStyle == "box" ? 2 : 0);
        style->onSelect = [this, styleIds](int index) {
            ChangeScaleGuide([&](sg::Settings& s) { s.arpeggioStyle = styleIds[static_cast<std::size_t>(index)]; });
        };
        std::vector<Ptr> row{FixedWidth(labelWidth(Tr("common.style")), Middle(Label(mTheme, Tr("common.style")))),
                             HGap(8), Middle(style)};
        float rowWidth = labelWidth(Tr("common.style")) + 8.0f + 3.0f * 84.0f;

        // A box takes every string under the hand, so there is nothing to choose.
        if (settings.arpeggioStyle != "box")
        {
            const auto choices = view["arpeggio"].value("stringChoices", std::vector<int>{});
            const int chosen = view["arpeggio"].value("strings", 0);
            std::vector<std::string> names;

            for (const int choice : choices)
            {
                names.push_back(std::to_string(choice));
            }

            auto strings = std::make_shared<Segmented>(mTheme, names, 36.0f);
            strings->AccessName(Tr("common.strings"));
            strings->Select(static_cast<int>(std::find(choices.begin(), choices.end(), chosen) - choices.begin()));
            strings->onSelect = [this, choices](int index) {
                ChangeScaleGuide(
                    [&](sg::Settings& s) { s.arpeggioStrings = choices[static_cast<std::size_t>(index)]; });
            };
            row.insert(row.end(),
                       {HGap(16),
                        FixedWidth(labelWidth(Tr("common.strings")), Middle(Label(mTheme, Tr("common.strings")))),
                        HGap(8), Middle(strings)});
            rowWidth += 16.0f + labelWidth(Tr("common.strings")) + 8.0f + 36.0f * static_cast<float>(names.size());
        }

        if (compact)
        {
            flow.push_back({FixedWidth(rowWidth, Row(row)), rowWidth});
        }
        else
        {
            row.push_back(Stretch());
            controls.push_back(VGap(10));
            controls.push_back(Row(row));
        }
    }

    // ── A progression's steps ──
    if (progression.is_object())
    {
        // The web's .sg-step buttons: the name and its numeral, the one showing lit, those played dimmed.
        std::vector<Ptr> stepButtons;
        float stepsWidth = 0.0f;
        const int at = progression.value("step", 0);
        int index = 0;

        for (const auto& c : progression["chords"])
        {
            using State = ProgressionStep::State;
            auto step = std::make_shared<ProgressionStep>(mTheme, c.value("name", ""), Numeral(c.value("numeral", "")),
                                                          index < at    ? State::Done
                                                          : index == at ? State::Active
                                                                        : State::Ahead);
            step->onClick = [this, index] { ScaleGuideStep(index); };
            stepsWidth += (index > 0 ? 4.0f : 0.0f) +
                          std::max(44.0f, 9.0f * static_cast<float>(c.value("name", "").size()) + 20.0f);

            if (index > 0)
            {
                stepButtons.push_back(HGap(4));
            }

            stepButtons.push_back(step);
            ++index;
        }

        auto stepper = Row(stepButtons);
        const auto button = [this](const std::string& glyph, const std::string& name, std::function<void()> click) {
            auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            b->Size(32, 30).Label(glyph, 12.0f);
            b->AccessName(name);
            b->onClick = std::move(click);
            return b;
        };
        // LISTEN is always on, so the rounds it counts always show.
        auto round = std::make_shared<Text>(mTheme, Tr("scaleGuide.round", {{"value", mScaleGuideRound}}), 11.0f);
        round->Colour(mTheme.TextMuted());
        std::vector<Ptr> row;

        row.insert(
            row.end(),
            {// A long progression scrolls its steps only when they would not fit beside the buttons.
             Middle(stepsWidth > width - 300.0f ? HScroll(stepper) : stepper), HGap(8),
             Middle(button("\xE2\x97\x80", Tr("jam.backOneChord2"), [this] { ScaleGuideStep(mScaleGuideStep - 1); })),
             HGap(4),
             Middle(
                 button("\xE2\x96\xB6", Tr("jam.forwardOneChord2"), [this] { ScaleGuideStep(mScaleGuideStep + 1); })),
             HGap(4),
             Middle(button("\xE2\x86\xBA", Tr("jam.restartFromTheTop"),
                           [this] {
                               mScaleGuideRound = 1;
                               ScaleGuideStep(0);
                           })),
             HGap(10), Middle(FixedWidth(70, round)), Stretch()});

        if (stacked)
        {
            row.resize(row.size() - 3); // no room for the round
        }

        if (bar != nullptr)
        {
            controls.push_back(FixedHeight(metrics::Hit(34.0f), Row(row)));
        }
        else if (compact)
        {
            // A line of its own: a progression can be long.
            flow.push_back({Row(row), width});
        }
        else
        {
            controls.push_back(VGap(10));
            controls.push_back(Row(row));
        }
    }

    const auto positionLabel = chordMode ? Tr("common.shape") : Tr("common.position");
    float controlsHeight = 0.0f; // compact: the lines of controls together

    if (bar != nullptr)
    {
        // The rest is on the bar, and behind its guitar.
        controlsHeight = controls.empty() ? 0.0f : metrics::Hit(34.0f) + 8.0f;
    }
    else if (!compact)
    {
        controls.push_back(VGap(10));
        controls.push_back(Row({FixedWidth(labelWidth(positionLabel), Middle(Label(mTheme, positionLabel))), HGap(8),
                                Middle(positions), Stretch(),
                                FixedWidth(labelWidth(Tr("common.dots")), Middle(Label(mTheme, Tr("common.dots")))),
                                HGap(8), Middle(labels)}));
    }
    else
    {
        // The mode tabs, what is showing, an arpeggio's style, a progression's steps, the position,
        // the dots, and Play with the instrument, line after line as the width allows: two lines
        // on a 740 px window where the full layout's rows took four. LISTEN's readout takes what
        // the first line leaves; Play and the instrument keep to the right of theirs.
        const float gap = 10.0f;
        flow.insert(flow.begin(), {Middle(mode), modeWidth * 3.0f});
        flow.push_back({Middle(positions), positionSegment * static_cast<float>(positionNames.size())});
        flow.push_back({Middle(labels), labelSegment * static_cast<float>(labelNames.size())});
        flow.push_back({actions, actionsWidth});
        std::vector<std::vector<Ptr>> lines(1);
        float used = 0.0f;

        for (std::size_t i = 0; i < flow.size(); ++i)
        {
            const auto& [item, itemWidth] = flow[i];
            const bool last = i + 1 == flow.size();

            if (!lines.back().empty() && used + gap + itemWidth > width)
            {
                lines.emplace_back();
                used = 0.0f;
            }

            auto& line = lines.back();

            if (last)
            {
                // The readout fills the first line; on another line the actions sit at its right.
                line.push_back(lines.size() == 1 ? HGap(gap) : Stretch());
                line.push_back(actions);
                continue;
            }

            if (!line.empty())
            {
                line.push_back(HGap(gap));
            }

            line.push_back(item);
            used += (line.size() > 1 ? gap : 0.0f) + itemWidth;
        }

        for (std::size_t i = 0; i < lines.size(); ++i)
        {
            if (i == 0)
            {
                // What LISTEN heard, in the room the first line leaves (before the actions, when
                // they share it).
                auto& first = lines.front();
                const auto at = lines.size() == 1 ? first.end() - 2 : first.end();
                first.insert(at, {HGap(gap), Stretch(Middle(FixedHeight(20, live)))});
            }
            else
            {
                controls.push_back(VGap(6));
            }

            controls.push_back(Row(lines[i]));
        }

        const float lineHeight = metrics::Touch() ? metrics::kTouchTarget : 34.0f;
        controlsHeight = static_cast<float>(lines.size()) * lineHeight + static_cast<float>(lines.size() - 1) * 6.0f;
    }

    // ── The neck ──
    auto neck = std::make_shared<ScaleNeck>(mTheme, model, settings.labels, settings.leftHanded);
    mScaleNeck = neck;
    neck->onNote = [this, volume](int midi) { mSession.Commands().PlayScaleGuideNote(midi, volume()); };
    // LISTEN follows notes in Scales and Arpeggios; a chord is matched, not followed.
    neck->SetHeard(chordMode ? std::vector<int>{} : ScaleGuideHeard(), settings.listenEverywhere);
    neck->SetPlaying(mScaleGuideMoment.places);

    // A short compact window: the strings close up (to 24 px from 30) so the whole neck shows under
    // the controls, rather than its low strings under the footer. What is left of the stage under
    // the section chips (and their rule), the page's top margin, the controls and the gap under them.
    if (compact && model.openMidi.size() > 1)
    {
        const float room = bar != nullptr ? StageHeight() - PageBarHeight(true) - 8.0f - controlsHeight - 4.0f
                                          : StageHeight() - (metrics::Touch() ? 50.0f : 46.0f) - 1.0f - 10.0f -
                                                controlsHeight - 10.0f - 4.0f;
        const float strings = static_cast<float>(model.openMidi.size());
        neck->StringGap(std::clamp((room - ScaleNeck::HeightFor(model.openMidi.size(), 0.0f)) / (strings - 1.0f), 24.0f,
                                   bar != nullptr ? 34.0f : 30.0f));
    }

    mScaleRunTab.reset();
    mScaleProgressionTab.reset();

    // ── Chord boxes: the shapes, or a progression's strip ──
    std::vector<Ptr> boxes;

    if (progression.is_object() && chordMode)
    {
        int index = 0;

        for (const auto& c : progression["chords"])
        {
            if (c["shape"].is_object())
            {
                auto box = std::make_shared<ChordBoxView>(mTheme, ReadGuideShape(c["shape"]), model.openMidi,
                                                          model.capo, c.value("rootPitchClass", 0), settings.leftHanded,
                                                          Numeral(c.value("numeral", "")), c.value("name", ""),
                                                          index == progression.value("step", 0));
                const auto frets = ReadGuideShape(c["shape"]).frets;
                box->onClick = [this, index, frets, strum] {
                    strum(frets);
                    ScaleGuideStep(index, frets);
                };
                box->AccessName(Tr("scaleGuide.goToItAndHear", {{"value", c.value("name", "")}}));
                boxes.push_back(box);
                boxes.push_back(HGap(8));
            }
            else
            {
                // No shape in reach: the chord still has its place in the strip.
                auto title = std::make_shared<Text>(mTheme, Numeral(c.value("numeral", "")) + " " + c.value("name", ""),
                                                    12.0f, Weight::SemiBold);
                title->Colour(mTheme.TextSecondary()).Alignment(Text::Align::Centre);
                auto empty = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                const float boxWidth = ChordBoxView::WidthFor(model.openMidi.size());
                empty->Size(boxWidth, ChordBoxView::HeightFor(false)).Label(Tr("scaleGuide.noShape"), 11.0f);
                empty->Lit(index == progression.value("step", 0));
                empty->AccessName(Tr("scaleGuide.noShapeInReachGo", {{"value", c.value("name", "")}}));
                empty->onClick = [this, index] { ScaleGuideStep(index); };
                boxes.push_back(FixedWidth(boxWidth, Col({FixedHeight(18, title), empty})));
                boxes.push_back(HGap(8));
            }

            ++index;
        }
    }
    else if (chordMode)
    {
        for (std::size_t i = 0; i < model.shapes.size(); ++i)
        {
            const auto& shape = model.shapes[i];
            auto box = std::make_shared<ChordBoxView>(
                mTheme, shape, model.openMidi, model.capo, model.rootPitchClass, settings.leftHanded,
                shape.caged.empty() ? "" : Tr("common.shape3", {{"caged", shape.caged}}), "",
                static_cast<int>(i + 1) == model.position);
            box->onClick = [this, i, strum, frets = shape.frets] {
                ChangeScaleGuide([i](sg::Settings& s) { s.position = static_cast<int>(i + 1); });
                strum(frets);
            };
            box->AccessName(Tr("scaleGuide.showItAndHearIt",
                               {{"caged", (shape.caged.empty() ? Tr("common.shape2", {{"value", i + 1}})
                                                               : Tr("common.shape3", {{"caged", shape.caged}}))}}));
            boxes.push_back(box);
            boxes.push_back(HGap(8));
        }
    }

    const auto face = [this](Ptr content) { return Rounded(mTheme.ScaleGuide().surface, 12.0f, std::move(content)); };

    // ── The chord showing, as tab beside the boxes (the web UI's chordTab.ts): the progression's
    // current chord, or the shape picked; a hint while the whole neck shows ──
    Ptr chordTabCard;
    float chordTabWidth = 0.0f;

    if (chordMode && !boxes.empty())
    {
        std::optional<GuideShape> shape;
        std::string name = view.value("title", "");
        std::string caption;
        int root = model.rootPitchClass;

        if (progression.is_object())
        {
            const auto& chords = progression["chords"];
            const int at = progression.value("step", 0);

            if (chords.is_array() && at >= 0 && at < static_cast<int>(chords.size()))
            {
                const auto& c = chords[static_cast<std::size_t>(at)];
                name = c.value("name", "");
                caption = Numeral(c.value("numeral", ""));
                root = c.value("rootPitchClass", 0);

                if (const auto it = c.find("shape"); it != c.end() && it->is_object())
                {
                    shape = ReadGuideShape(*it);
                }
            }
        }
        else if (model.position > 0 && model.position <= static_cast<int>(model.shapes.size()))
        {
            shape = model.shapes[static_cast<std::size_t>(model.position - 1)];
            caption = shape->caged.empty() ? "" : Tr("common.shape3", {{"caged", shape->caged}});
        }

        auto title = std::make_shared<Text>(mTheme, name, 15.0f, Weight::SemiBold);
        title->Colour(mTheme.Text()).Fixed(true);
        auto sub = std::make_shared<Text>(mTheme, caption, 13.0f);
        sub->Colour(mTheme.TextSecondary()).Fixed(true);
        Ptr body;

        if (shape)
        {
            auto tab = std::make_shared<ChordTabView>(mTheme, *shape, model.openMidi, model.stringNames, root);
            chordTabWidth = tab->Width();
            body = tab;
        }
        else
        {
            chordTabWidth = 200.0f;
            auto hint = std::make_shared<Paragraph>(mTheme,
                                                    progression.is_object() ? Tr("scaleGuide.noShapeForThisChord")
                                                                            : Tr("scaleGuide.pickAShapeToSee"),
                                                    chordTabWidth, 12.0f);
            hint->Colour(mTheme.TextMuted());
            body = hint;
        }

        chordTabWidth += 28.0f;
        chordTabCard = FixedWidth(
            chordTabWidth,
            face(Pad(14, 10, 14, 8,
                     Col({FixedHeight(24, Row({Middle(title), HGap(8), Middle(sub), Stretch()})), VGap(4), body}))));
    }

    // ── An arpeggio's run as tab, or why there is none ──
    Ptr tabCard;

    if (arpeggioMode || model.Run() != nullptr)
    {
        const auto note = [&](const std::string& text) {
            auto p = std::make_shared<Paragraph>(mTheme, text, std::max(200.0f, width - 40.0f), 12.0f);
            p->Colour(mTheme.TextMuted());
            return p;
        };
        const auto* run = model.Run();

        if (wholeRun)
        {
            // A progression's arpeggios: the whole of it, a bar for each chord, running on to new
            // lines at the page's width. A bar shows its chord on the neck and plays.
            const auto& all = wholeRun->run;
            auto name = std::make_shared<Text>(mTheme, all.name.empty() ? Tr("scaleGuide.progression") : all.name,
                                               15.0f, Weight::SemiBold);
            name->Colour(mTheme.Text());
            auto frets = std::make_shared<Text>(
                mTheme,
                all.steps.empty() ? ""
                : all.fretFrom == all.fretTo
                    ? Tr("common.fret", {{"fretFrom", all.fretFrom}})
                    : Tr("scaleGuide.frets", {{"fretFrom", all.fretFrom}, {"fretTo", all.fretTo}}),
                13.0f);
            frets->Colour(mTheme.TextSecondary());
            auto slides = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            slides->Size(84, 30).Label("\xE2\x97\x8F Slides", 11.0f).Lit(settings.arpeggioSlides);
            slides->AccessName(Tr("scaleGuide.slidesSlideFromEachShape"));

            if (settings.arpeggioSlides)
            {
                slides->Ink(mTheme.Success());
            }

            slides->onClick = [this] {
                ChangeScaleGuide([](sg::Settings& s) { s.arpeggioSlides = !s.arpeggioSlides; });
            };
            const float tabWidth = std::max(240.0f, width - 32.0f);
            auto tab = std::make_shared<ProgressionTabView>(mTheme, *wholeRun, model.stringNames, tabWidth,
                                                            progression.value("step", 0));
            tab->SetPlaying(mScaleGuideMoment.steps);
            mScaleProgressionTab = tab;
            tab->onBar = [this, volume](int chord) {
                // The bar's chord on the neck, and that bar alone played, in place of what was sounding.
                ScaleGuideStep(chord);
                const auto request = sg::ViewRequest(
                    sg::LoadSettings(mState.appSettings), sg::LoadProgressions(mState.appSettings), mScaleGuideStep, {},
                    mScaleGuideAnchor, mScaleGuideDraft ? &*mScaleGuideDraft : nullptr);
                mSession.Commands().PlayScaleGuide(request, volume(), mScaleGuideStep);
            };
            const auto head = stacked ? Row({Middle(name), HGap(8), Middle(slides), HGap(8), Middle(playButton())})
                                      : Row({Middle(FixedWidth(200, name)), HGap(10), Middle(FixedWidth(120, frets)),
                                             Stretch(), Middle(slides), HGap(8), Middle(playButton())});
            tabCard = face(Pad(16, 10, 16, 10,
                               Col({FixedHeight(30, head), VGap(4), HScroll(tab), VGap(4),
                                    note(view["arpeggio"].value("advice", ""))})));
        }
        else if (run != nullptr)
        {
            auto name = std::make_shared<Text>(mTheme, run->name, 15.0f, Weight::SemiBold);
            name->Colour(mTheme.Text());
            auto frets = std::make_shared<Text>(
                mTheme,
                run->fretFrom == run->fretTo
                    ? Tr("common.fret", {{"fretFrom", run->fretFrom}})
                    : Tr("scaleGuide.frets", {{"fretFrom", run->fretFrom}, {"fretTo", run->fretTo}}),
                13.0f);
            frets->Colour(mTheme.TextSecondary());
            auto tab = std::make_shared<RunTabView>(mTheme, *run, model.stringNames);
            tab->SetPlaying(mScaleGuideMoment.steps);
            mScaleRunTab = tab;
            const auto head =
                stacked ? Row({Middle(name), HGap(8), Middle(FixedWidth(84, frets)), HGap(4), Middle(playButton())})
                        : Row({Middle(FixedWidth(180, name)), HGap(10), Middle(FixedWidth(120, frets)), Stretch(),
                               Middle(playButton())});
            tabCard = face(Pad(16, 10, 16, 10,
                               Col({FixedHeight(30, head), VGap(4), HScroll(tab), VGap(4),
                                    arpeggioMode ? Ptr(note(view["arpeggio"].value("advice", ""))) : Ptr(VGap(0))})));
        }
        else
        {
            const auto text =
                model.runs.empty() ? view["arpeggio"].value("empty", "") : Tr("scaleGuide.pickAPositionToSee");
            tabCard = face(Pad(16, 10, 16, 10, note(text)));
        }
    }

    // ── Summary: the root, the name and notes, then the scale's chords or the chord's formula ──
    const auto tones = view.value("tones", nlohmann::json::array());
    std::string notes;

    for (const auto& t : tones)
    {
        notes += (notes.empty() ? "" : "  ") + t.value("name", "");
    }

    if (!chordInfo && !tones.empty())
    {
        notes += "  " + tones[0].value("name", "");
    }

    auto badge =
        std::make_shared<Text>(mTheme, tones.empty() ? "" : tones[0].value("name", ""), 26.0f, Weight::SemiBold);
    badge->Colour(mTheme.Accent()).Alignment(Text::Align::Centre);
    auto summaryName = std::make_shared<Text>(mTheme,
                                              chordInfo ? view["chord"].value("name", "") + " \xC2\xB7 " +
                                                              view["chord"].value("quality", "")
                                                        : view["scale"].value("name", ""),
                                              19.0f);
    summaryName->Colour(mTheme.Text());
    auto summaryNotes = std::make_shared<Text>(mTheme, notes, 14.0f);
    summaryNotes->Colour(mTheme.TextSecondary());

    std::vector<Ptr> pills;
    std::string middleLabel = chordInfo ? Tr("common.formula") : Tr("common.chords");
    mScaleGuidePills.clear();

    if (chordInfo)
    {
        // The web's .sg-pill per chord tone; LISTEN edges each as it is heard or missed.
        for (std::size_t i = 0; i < tones.size(); ++i)
        {
            auto pill =
                std::make_shared<TonePill>(mTheme, tones[i].value("interval", ""), tones[i].value("name", ""), i == 0);
            mScaleGuidePills.push_back(pill);
            pills.push_back(pill);
            pills.push_back(HGap(6));
        }
    }
    else if (view["scale"]["diatonic"].empty())
    {
        middleLabel = Tr("common.steps");
        auto steps = std::make_shared<Text>(mTheme, view["scale"].value("steps", ""), 15.0f, Weight::Medium);
        steps->Colour(mTheme.Text());
        pills.push_back(FixedHeight(30, steps));
    }
    else
    {
        for (const auto& c : view["scale"]["diatonic"])
        {
            auto pill = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            pill->Size(58, 34).Label(c.value("name", ""), 13.0f).Lit(&c == &view["scale"]["diatonic"][0]);
            pill->AccessName(
                Tr("scaleGuide.openInChords2", {{"value", c.value("name", "")}, {"value2", c.value("numeral", "")}}));
            const int root = c.value("rootPitchClass", 0);
            const auto quality = c.value("quality", "");
            pill->onClick = [this, root, quality] {
                ChangeScaleGuide([root, quality](sg::Settings& s) {
                    s.mode = "chord";
                    s.key = root;
                    s.chord = quality.empty() ? "maj" : quality;
                    s.progression.clear();
                });
            };
            pills.push_back(pill);
            pills.push_back(HGap(6));
        }
    }

    // Padded so a scale's face, lit on hover, has room round the text.
    Ptr identity = Pad(8, 4, 8, 4,
                       Row({FixedWidth(56, Middle(FixedHeight(40, badge))), HGap(12),
                            Stretch(Col({Label(mTheme, arpeggioMode ? Tr("common.arpeggio")
                                                       : chordMode  ? Tr("common.chord")
                                                                    : Tr("common.scale")),
                                         VGap(2), FixedHeight(26, summaryName), FixedHeight(20, summaryNotes)}))}));

    // A scale's name and notes play it, one octave up and back.
    if (!chordMode && !arpeggioMode && !tones.empty())
    {
        auto area = std::make_shared<PlayArea>(mTheme, playing);
        area->AccessName(Tr("scaleGuide.hearTheScaleOneOctave"));
        area->onClick = [togglePlay] { togglePlay(true); };
        identity = Over(area, identity);
    }

    // A scroller has no height of its own; this leaves the pills clear of its bar.
    const Ptr pillRow = stacked && settings.mode != "scale" ? FixedHeight(50, HScroll(Row(pills))) : Row(pills);
    const Ptr middle = Col({Label(mTheme, middleLabel), VGap(6), pillRow});
    std::vector<Ptr> summaryColumns;

    if (stacked)
    {
        identity = Col({identity, VGap(10), middle});
    }
    else
    {
        summaryColumns = {Stretch(identity), HGap(18), Stretch(middle, 1.6)};
    }

    // Chords: the wheel LISTEN draws what it hears on, and the ring a strum must fill.
    if (chordMode && !tones.empty())
    {
        std::vector<ChordWheelView::Tone> wheelTones;

        for (const auto& t : tones)
        {
            wheelTones.push_back(
                {t.value("pitchClass", 0), settings.labels == "name" ? t.value("name", "") : t.value("interval", "")});
        }

        auto wheel = std::make_shared<ChordWheelView>(mTheme, std::move(wheelTones), mScaleGuideEar.Rule().share);
        mScaleGuideWheel = wheel;
        auto hint = std::make_shared<Paragraph>(mTheme, Tr("jam.fillTheRingWithThe"), 150.0f, 11.0f);
        hint->Colour(mTheme.TextMuted());
        summaryColumns.push_back(HGap(stacked ? 0.0f : 18.0f));
        summaryColumns.push_back(Middle(wheel));
        summaryColumns.push_back(HGap(10));
        summaryColumns.push_back(FixedWidth(150, Middle(hint)));
    }
    else
    {
        mScaleGuideWheel.reset();
    }

    // What LISTEN heard, beside the rest on a wide page, under it on a narrow one.
    const auto heard = ScaleGuideHeardColumn(chordMode);
    const bool heardBeside = heard && width >= 900.0f;

    if (heardBeside)
    {
        summaryColumns.push_back(HGap(18));
        summaryColumns.push_back(Stretch(heard, 1.2));
    }

    Ptr summary = Row(summaryColumns);

    if (stacked)
    {
        // The wheel and what was heard under the name, where there are any.
        const bool more = !summaryColumns.empty();
        summaryColumns.push_back(Stretch());
        summary = more ? Col({identity, VGap(12), Row(summaryColumns)}) : identity;
    }

    if (heard && !heardBeside)
    {
        summary = Col({summary, VGap(12), heard});
    }

    // The web's quick reference: what this view is for and how to move through it.
    std::string reference;

    if (arpeggioMode)
    {
        reference = view.contains("arpeggio") ? view["arpeggio"].value("advice", "") : "";
    }
    else if (chordMode && progression.is_object())
    {
        reference = Tr("scaleGuide.nextOrTheArrowKeys", {{"next", progression.value("next", "")}});
    }
    else if (chordMode && model.position > 0 && model.position <= static_cast<int>(model.shapes.size()))
    {
        const auto& caged = model.shapes[static_cast<std::size_t>(model.position - 1)].caged;
        reference = Tr("scaleGuide.numbersAreFingersIsA",
                       {{"caged", (caged.empty() ? std::string() : Tr("scaleGuide.theShape", {{"caged", caged}}))}});
    }
    else if (chordMode)
    {
        reference = Tr("scaleGuide.pickAShapeToSeeOne");
    }
    else
    {
        reference = Tr("scaleGuide.stepsPickAPositionFor", {{"steps", view["scale"].value("steps", "")}});
    }

    if (!reference.empty())
    {
        auto text =
            std::make_shared<Paragraph>(mTheme, reference, std::max(200.0f, width - (stacked ? 34.0f : 160.0f)), 12.0f);
        text->Colour(mTheme.TextSecondary());
        const auto title = Label(mTheme, Tr("common.quickReference"));
        summary = Col({summary, VGap(12),
                       stacked ? Col({title, VGap(4), text}) : Row({FixedWidth(130, title), HGap(8), Stretch(text)})});
    }

    // The cards' faces only: a Rounded draws, it never takes a click from what is on it.
    const auto& card = face;
    std::vector<Ptr> page;

    if (!controls.empty())
    {
        page = {Col(controls), VGap(bar != nullptr ? 8.0f : 10.0f)};
    }

    if (mScaleGuideDraft)
    {
        page.push_back(BuildScaleGuideEditor());
        page.push_back(VGap(10));
    }

    page.insert(page.end(), {// The neck fills the page; only a page narrower than its least width scrolls it.
                             width >= 600.0f ? Ptr(neck) : HScroll(neck)});

    if (bar != nullptr)
    {
        // What LISTEN heard, which the page's first line has room for elsewhere.
        page.push_back(FixedHeight(20, live));
    }

    if (!boxes.empty())
    {
        page.push_back(VGap(10));
        // Each box is followed by its gap.
        float boxesWidth = 0.0f;

        for (std::size_t i = 0; i + 1 < boxes.size(); i += 2)
        {
            boxesWidth += ChordBoxView::WidthFor(model.openMidi.size()) + 8.0f;
        }

        if (!chordTabCard)
        {
            page.push_back(HScroll(Row(boxes)));
        }
        else if (boxesWidth + 2.0f + chordTabWidth <= width)
        {
            // The tab right after the boxes.
            page.push_back(Row({Row(boxes), HGap(2), chordTabCard, Stretch()}));
        }
        else if (width >= chordTabWidth * 2.0f + 40.0f)
        {
            // The boxes scroll in what the tab leaves them.
            page.push_back(Row({HScroll(Row(boxes)), HGap(10), chordTabCard}));
        }
        else
        {
            page.push_back(HScroll(Row(boxes)));
            page.push_back(VGap(10));
            page.push_back(Row({chordTabCard, Stretch()}));
        }
    }

    if (tabCard)
    {
        page.push_back(VGap(10));
        page.push_back(tabCard);
    }

    page.push_back(VGap(12));
    page.push_back(card(Pad(16, 12, 16, 12, summary)));
    page.push_back(VGap(16));
    return Col(page);
}

void Shell::SyncScaleGuidePlayback()
{
    // As the web UI follows it (ts/scaleGuide/playback.ts): each note lit for as long as it sounds,
    // from the moment the engine said when they fall.
    sg::PlaybackMoment moment;

    if (ScaleGuidePlaying() && mPage == Page::Jam && mJamSection == JamSection::Scales)
    {
        moment = sg::PlaybackAt(mState.demo.scaleGuide, (UiSession::Now() - mState.demo.scaleGuideAt) * 1000.0);
    }

    if (moment == mScaleGuideMoment)
    {
        return;
    }

    const bool chordMoved = moment.chord != mScaleGuideMoment.chord;
    mScaleGuideMoment = std::move(moment);

    // A progression's arpeggios step the guide on as each chord comes: the page is rebuilt for it,
    // lit as this moment has it.
    if (chordMoved && mScaleGuideMoment.chord >= 0 && mScaleGuideMoment.chord != mScaleGuideStep)
    {
        ScaleGuideStep(mScaleGuideMoment.chord);
        return;
    }

    if (const auto neck = mScaleNeck.lock(); neck && neck->SetPlaying(mScaleGuideMoment.places))
    {
        mSession.Repaint(*neck);
    }

    if (const auto tab = mScaleRunTab.lock(); tab && tab->SetPlaying(mScaleGuideMoment.steps))
    {
        mSession.Repaint(*tab);
    }

    if (const auto tab = mScaleProgressionTab.lock(); tab && tab->SetPlaying(mScaleGuideMoment.steps))
    {
        mSession.Repaint(*tab);
    }
}

std::vector<int> Shell::ScaleGuideHeard() const
{
    std::vector<int> notes;

    if (const auto current = mScaleGuideFollower.Current())
    {
        notes.push_back(*current);
    }

    for (const int note : mScaleGuideFollower.Trail())
    {
        notes.push_back(note);
    }

    return notes;
}

namespace
{
/// The chords heard before the one showing, newest first.
std::string HeardTrail(const sg::Heard& heard)
{
    std::string trail;

    for (const auto& name : heard.recent)
    {
        trail += (trail.empty() ? "" : "  ") + name;
    }

    return trail;
}
} // namespace

Ptr Shell::ScaleGuideHeardColumn(bool chordMode)
{
    const auto& heard = mScaleGuideHeard;
    mScaleGuideHeardChord.reset();
    mScaleGuideHeardTrail.reset();
    mScaleGuideHeardKey.reset();

    if (!mScaleGuideListening || (!heard.hasKey && !(chordMode && heard.hasChord)))
    {
        return nullptr;
    }

    // A tap shows what was heard: the chord on its own in Chords, the key's scale in Scales.
    const auto tapToShow = [this](bool chord, const std::string& name, Ptr content) {
        auto area = std::make_shared<PlayArea>(mTheme, false);
        area->AccessName(name);
        area->onClick = [this, chord] {
            const auto shown = mScaleGuideHeard;
            ChangeScaleGuide([shown, chord](sg::Settings& s) { sg::ApplyHeard(shown, chord, s); });
        };
        return Over(area, Pad(8, 2, 8, 2, std::move(content)));
    };
    std::vector<Ptr> column = {Label(mTheme, Tr("common.heard")), VGap(6)};

    if (chordMode && heard.hasChord)
    {
        auto chord = std::make_shared<Text>(mTheme, heard.chord, 22.0f, Weight::SemiBold);
        chord->Colour(heard.ringing ? mTheme.Success() : mTheme.TextSecondary());
        auto trail = std::make_shared<Text>(mTheme, HeardTrail(heard), 14.0f, Weight::SemiBold);
        trail->Colour(mTheme.TextMuted());
        mScaleGuideHeardChord = chord;
        mScaleGuideHeardTrail = trail;
        column.push_back(
            FixedHeight(36, Row({FixedWidth(120, tapToShow(true, Tr("scaleGuide.showTheChordHeard"), Middle(chord))),
                                 HGap(10), Stretch(Middle(trail))})));
        column.push_back(VGap(4));
    }

    if (heard.hasKey)
    {
        auto key = std::make_shared<Text>(mTheme, sg::HeardKeyText(heard), 13.0f, Weight::Medium);
        key->Colour(mTheme.Text());
        mScaleGuideHeardKey = key;
        column.push_back(FixedHeight(24, tapToShow(false, Tr("scaleGuide.showTheScaleOfThe"), Middle(key))));
    }

    return Col(column);
}

void Shell::SyncScaleGuideHeard(const sg::Heard& reading, bool chordMode)
{
    auto heard = reading;

    // Only Chords names a chord; elsewhere the key is all.
    if (!chordMode)
    {
        heard.hasChord = false;
        heard.chord.clear();
        heard.chordId.clear();
        heard.ringing = false;
        heard.recent.clear();
    }

    if (heard == mScaleGuideHeard)
    {
        return;
    }

    const bool reshaped = heard.hasKey != mScaleGuideHeard.hasKey || heard.hasChord != mScaleGuideHeard.hasChord;
    mScaleGuideHeard = heard;

    if (reshaped)
    {
        Mark(kPage);
        return;
    }

    if (const auto chord = mScaleGuideHeardChord.lock())
    {
        chord->Set(heard.chord).Colour(heard.ringing ? mTheme.Success() : mTheme.TextSecondary());
        mSession.Repaint(*chord);
    }

    if (const auto trail = mScaleGuideHeardTrail.lock())
    {
        trail->Set(HeardTrail(heard));
        mSession.Repaint(*trail);
    }

    if (const auto key = mScaleGuideHeardKey.lock())
    {
        key->Set(sg::HeardKeyText(heard));
        mSession.Repaint(*key);
    }
}

void Shell::SyncScaleGuideListen()
{
    const auto settings = sg::LoadSettings(mState.appSettings);
    // LISTEN has no switch: it is on whenever the guide shows, and off as soon as it does not.
    const bool wanted = mPage == Page::Jam && mJamSection == JamSection::Scales;
    const bool chroma = wanted && settings.mode == "chord";

    if (wanted != mScaleGuideListening || chroma != mScaleGuideChroma)
    {
        if (wanted || mScaleGuideListening)
        {
            mSession.Commands().SetTunerListening(wanted, chroma);
        }

        mScaleGuideListening = wanted;
        mScaleGuideChroma = chroma;
        mScaleGuideFollower.Reset();
        mScaleGuideStrums.Reset();
        mScaleGuideReadout.clear();

        // Each visit to the guide starts the ear at its middle.
        if (!wanted)
        {
            mScaleGuideEar.Reset();
        }

        mScaleGuideHeard = {};
        Mark(kPage);
        return;
    }

    const auto& tuner = mState.tuner;

    if (!wanted || tuner.readings == mScaleGuideReadings || mScaleGuideView.is_null())
    {
        return;
    }

    mScaleGuideReadings = tuner.readings;
    SyncScaleGuideHeard(tuner.heard, chroma);
    using Readout = ScaleGuideReadoutState;
    const auto setReadout = [this](std::string text, Readout state = Readout::Right) {
        // A phone has only what was heard under its neck, not the prompt to play.
        if (state == Readout::Prompt && Phone())
        {
            text.clear();
        }

        if (text == mScaleGuideReadout && state == mScaleGuideReadoutState)
        {
            return;
        }

        mScaleGuideReadout = std::move(text);
        mScaleGuideReadoutState = state;

        if (const auto live = mScaleGuideLive.lock())
        {
            live->Set(mScaleGuideReadout);
            live->Colour(ReadoutColour(mTheme, mScaleGuideReadoutState));
            mSession.Repaint(*live);
        }
    };
    const auto tones = mScaleGuideView.value("tones", nlohmann::json::array());

    if (!chroma)
    {
        if (!mScaleGuideFollower.Push(tuner.detected ? sg::ReadingMidi(tuner.noteName, tuner.octave) : std::nullopt))
        {
            return;
        }

        if (const auto neck = mScaleNeck.lock(); neck && neck->SetHeard(ScaleGuideHeard(), settings.listenEverywhere))
        {
            mSession.Repaint(*neck);
        }

        const auto current = mScaleGuideFollower.Current();

        if (!current)
        {
            setReadout("");
            return;
        }

        const int pc = ((*current % 12) + 12) % 12;
        const auto tone =
            std::find_if(tones.begin(), tones.end(), [pc](const auto& t) { return t.value("pitchClass", -1) == pc; });
        setReadout(tone != tones.end()
                       ? Tr("scaleGuide.ofThe2", {{"tone", tone->value("name", "")},
                                                  {"tone2", tone->value("interval", "")},
                                                  {"mode", settings.mode}})
                       : Tr("scaleGuide.outsideThe2",
                            {{"find", tuner.noteName.substr(0, tuner.noteName.find('/'))}, {"mode", settings.mode}}),
                   tone != tones.end() ? Readout::Right : Readout::Wrong);
        return;
    }

    // None while the sound fades into the noise: what was heard stands, and only the level counts.
    if (!tuner.hasChroma)
    {
        mScaleGuideStrums.Push(tuner.levelDb, false);
        return;
    }

    std::vector<sg::ChordTone> chordTones;

    for (const auto& t : tones)
    {
        chordTones.push_back({t.value("pitchClass", 0), t.value("interval", "")});
    }

    const int root = chordTones.empty() ? 0 : chordTones.front().pitchClass;
    // The engine sends an all-zero chroma while the guitar is silent (music/ListenAnalysis.h ListenGate).
    const bool loud = std::any_of(tuner.chroma.begin(), tuner.chroma.end(), [](float v) { return v > 0.0f; });
    const auto match = loud ? sg::MatchChord(tuner.chroma, root, chordTones, mScaleGuideEar.Rule()) : sg::ChordMatch{};
    const bool landed = mScaleGuideStrums.Push(tuner.levelDb, loud && match.ok);

    if (landed)
    {
        mScaleGuideEar.Landed();
        mScaleGuideLandedUntil = UiSession::Now() + 0.7;
    }
    else
    {
        mScaleGuideEar.Push(loud, match.ok);
    }

    // The formula's pills: green for a tone heard, red for one the strum missed.
    for (std::size_t i = 0; i < mScaleGuidePills.size() && i < chordTones.size(); ++i)
    {
        if (const auto pill = mScaleGuidePills[i].lock())
        {
            const bool heardTone = loud && i < match.heard.size() && match.heard[i];
            const bool missingTone = loud && std::find(match.missing.begin(), match.missing.end(),
                                                       chordTones[i].pitchClass) != match.missing.end();

            if (pill->Set(heardTone, missingTone))
            {
                mSession.Repaint(*pill);
            }
        }
    }

    if (const auto wheel = mScaleGuideWheel.lock())
    {
        std::optional<ChordWheelView::Reading> reading;

        if (loud)
        {
            reading = ChordWheelView::Reading{match.spread, match.share, match.missing, match.ok};
        }

        if (wheel->Set(reading, mScaleGuideEar.Rule().share, UiSession::Now() < mScaleGuideLandedUntil))
        {
            mSession.Repaint(*wheel);
        }
    }

    if (landed)
    {
        if (mScaleGuideView.contains("progression"))
        {
            const auto& progression = mScaleGuideView["progression"];

            if (progression.value("step", 0) == static_cast<int>(progression["chords"].size()) - 1)
            {
                ++mScaleGuideRound;
            }

            mScaleGuideReadout = "\xE2\x9C\x93 Clean";
            mScaleGuideReadoutState = Readout::Right;
            ScaleGuideStep(mScaleGuideStep + 1);
        }
        else
        {
            setReadout(Tr("scaleGuide.clean2", {{"cleanCount", ++mScaleGuideClean}}));
        }

        return;
    }

    if (!loud)
    {
        setReadout(Tr("common.play2", {{"title", mScaleGuideView.value("title", "")}}), Readout::Prompt);
        return;
    }

    std::string missing;

    for (const auto& t : tones)
    {
        if (std::find(match.missing.begin(), match.missing.end(), t.value("pitchClass", -1)) != match.missing.end())
        {
            missing += (missing.empty() ? "" : " ") + t.value("name", "");
        }
    }

    setReadout(missing.empty()
                   ? Tr("common.play2", {{"title", mScaleGuideView.value("title", "")}})
                   : Tr("scaleGuide.missing2", {{"title", mScaleGuideView.value("title", "")}, {"missing", missing}}),
               missing.empty() ? Readout::Prompt : Readout::Wrong);
}
} // namespace nanoq::ui
