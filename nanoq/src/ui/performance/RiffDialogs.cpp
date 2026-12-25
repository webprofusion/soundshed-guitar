// Riff capture and the riff library, as the web UI's riffLibrary.ts has them (the riff capture
// and save modals, and the Jam panel's Riff Library). The engine records, trims, previews and
// keeps the riffs (PluginControllerRiffs.cpp); these dialogs drive it and show what it reports
// (uiclient/Riffs.h, Topic::Riffs).
//
// Capture counts in, then records from the first note it hears, up to 64 bars; Stop ends the
// take. The take is then trimmed with the markers on its waveform, previewed, and saved as a
// new riff (or as another take of the riff being edited).

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/FrameParts.h"
#include "ui/shell/Shell.h"

#include "ui/performance/RiffEditHelpers.h"
#include "ui/performance/Waveform.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/Looper.h"
#include "uiclient/Riffs.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdio>

namespace nanoq::ui
{
using guitarfx::uiclient::Topic;

namespace
{
using guitarfx::uiclient::RiffCapture;

std::string TrimText(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t");
    const auto last = text.find_last_not_of(" \t");
    return first == std::string::npos ? std::string() : text.substr(first, last - first + 1);
}

std::string JoinList(const std::vector<std::string>& items)
{
    std::string out;

    for (const auto& item : items)
    {
        out += (out.empty() ? "" : ", ") + item;
    }

    return out;
}
} // namespace

void Shell::OpenRiffCapture(bool arm, const std::string& appendRiffId)
{
    CloseOverlay();
    auto& commands = mSession.Commands();

    if (mState.riffs.capture.tempoBpm > 0.0)
    {
        mRiffTempo = mState.riffs.capture.tempoBpm;
    }
    else if (mRiffTempo <= 0.0)
    {
        mRiffTempo = mState.metronome.bpm;
    }

    const auto* editing = appendRiffId.empty() ? nullptr : mState.riffs.Find(appendRiffId);
    // The markers (0..1 of the take), the take they were set for, and the preview's repeat.
    const auto takeMarks = [this]() -> std::pair<float, float> {
        const auto& c = mState.riffs.capture;

        // Auto Record's take is minutes long: the markers are round the last performance.
        if (c.source == "autoRecord")
        {
            return {static_cast<float>(c.trimStartRatio), static_cast<float>(c.trimEndRatio)};
        }

        return {0.0f, 1.0f};
    };
    auto marks = std::make_shared<std::pair<float, float>>(takeMarks());
    auto markedSerial = std::make_shared<int>(mState.riffs.capture.serial);
    auto repeat = std::make_shared<bool>(true);
    auto lastRegionSend = std::make_shared<double>(0.0);
    const int savedSerial = mState.riffs.savedSerial;

    const auto label = [this](const char* text) {
        auto t = std::make_shared<Text>(mTheme, text, 10.0f, Weight::SemiBold);
        t->Colour(mTheme.TextMuted());
        return t;
    };
    const auto small = [this](const std::string& text) {
        auto b = std::make_shared<Button>(mTheme, text, std::function<void()>{}, Button::Style::Plain);
        b->MinWidth(34).TextSize(11.0f);
        return b;
    };

    // ── The take's settings: tempo, count-in, click ──
    auto tempo = std::make_shared<Text>(mTheme, "", 12.0f, Weight::SemiBold);
    tempo->Alignment(HAlign::Centre);
    auto slower = small("-"), faster = small("+");
    auto fromMetronome = small(Tr("common.metronome"));
    fromMetronome->MinWidth(90);
    std::vector<std::shared_ptr<Button>> countIn;

    for (const char* text : {"None", "1 bar", "2 bars"})
    {
        countIn.push_back(small(text));
    }

    auto click = std::make_shared<CheckBox>(mTheme, Tr("common.click"));

    auto record =
        std::make_shared<Button>(mTheme, Tr("common.record"), std::function<void()>{}, Button::Style::Primary);
    record->MinWidth(110);
    auto status = std::make_shared<Text>(mTheme, "", 11.0f);
    auto wave = std::make_shared<Waveform>(mTheme, 96.0f);

    // ── Trim and preview ──
    auto startText = std::make_shared<Text>(mTheme, "", 11.0f);
    auto endText = std::make_shared<Text>(mTheme, "", 11.0f);
    endText->Alignment(HAlign::Right);
    startText->Colour(mTheme.TextSecondary());
    endText->Colour(mTheme.TextSecondary());
    auto preview = std::make_shared<Button>(mTheme, Tr("common.play"), std::function<void()>{}, Button::Style::Plain);
    preview->MinWidth(80);
    auto repeatButton = std::make_shared<CheckBox>(mTheme, Tr("common.repeat"));
    auto crop =
        std::make_shared<Button>(mTheme, Tr("riffs.cropToMarkers"), std::function<void()>{}, Button::Style::Plain);
    crop->MinWidth(130);

    // ── Save ──
    auto [titleElement, titleBox] = el::input_box(Tr("common.title"), Font(Weight::Regular), 1.0f);
    auto [tagsElement, tagsBox] = el::input_box(Tr("common.tags"), Font(Weight::Regular), 1.0f);
    std::shared_ptr<el::basic_input_box> title = titleBox, tags = tagsBox;
    auto favourite = std::make_shared<CheckBox>(mTheme, Tr("common.favourite"));
    auto favouriteOn = std::make_shared<bool>(editing != nullptr && editing->favorite);
    const std::string activePresetLabel =
        mState.activePreset && !mState.activePreset->name.empty() ? mState.activePreset->name : mState.activePresetId;
    auto storePreset = std::make_shared<CheckBox>(
        mTheme, activePresetLabel.empty() ? Tr("riffs.storePresetNoneActive")
                                          : Tr("riffs.storePreset", {{"activePresetLabel", activePresetLabel}}));
    auto storePresetOn = std::make_shared<bool>(!mState.activePresetId.empty());

    if (editing != nullptr)
    {
        title->set_text(editing->title);
        tags->set_text(JoinList(editing->tags));
    }
    else
    {
        title->set_text("riff-" + std::to_string(mState.riffs.riffs.size() + 1));

        // As the web UI does: a new riff starts with the tags of the one saved last.
        if (!mState.riffs.riffs.empty())
        {
            tags->set_text(JoinList(mState.riffs.riffs.back().tags));
        }
    }

    auto save = std::make_shared<Button>(mTheme, editing != nullptr ? Tr("riffs.saveTake") : Tr("common.saveRiff"),
                                         std::function<void()>{}, Button::Style::Primary);
    save->MinWidth(110);
    // A take recorded here, or kept by Auto Record, goes with the dialog, so closing asks first. One
    // that was there when it opened is not this dialog's to ask about. Save is the dialog's own, which
    // closes it once the riff has a title; one still being recorded can only be discarded.
    const auto keepTake = std::make_shared<std::function<void()>>();
    const auto leave = [this, keepTake, atOpening = mState.riffs.capture.takeId] {
        const auto& c = mState.riffs.capture;

        if (c.phase == RiffCapture::Phase::Recording)
        {
            OpenConfirm(Tr("riffs.unsavedTake"), Tr("riffs.discardThisTake"), Tr("common.discard"), [] {});
            return;
        }

        if (c.phase == RiffCapture::Phase::Complete && c.hasAudio &&
            (c.takeId != atOpening || c.takeId == mAutoRecordTakeId))
        {
            AskToSave(
                Tr("riffs.thisTakeHasNotBeen"), [keepTake] { (*keepTake)(); },
                [this, takeId = c.takeId] {
                    CloseOverlay();
                    mSession.Commands().DiscardRiffTake(takeId);
                });
            return;
        }

        CloseOverlay();
    };
    auto close = std::make_shared<Button>(mTheme, Tr("common.close"), leave, Button::Style::Plain);
    close->MinWidth(88);

    const auto sampleRate = [this] { return mState.telemetry.sampleRate; };
    const auto previewing = [this] {
        const auto& c = mState.riffs.capture;
        return mState.demo.playing && !c.takeId.empty() && mState.demo.previewId == c.takeId;
    };

    // The waveform shows once a take is recording, and its marks and the fields to save it once
    // there is one: before that there is nothing for them to work on.
    struct Shown
    {
        bool wave = false, take = false;
        SlotPtr waveSlot = MakeSlot(), takeSlot = MakeSlot();
        Ptr waveRows, takeRows;
    };

    const auto shown = std::make_shared<Shown>();
    auto closePosted = std::make_shared<bool>(false);
    auto sync = [this, tempo, countIn, click, record, status, wave, startText, endText, preview, repeatButton, crop,
                 favourite, favouriteOn, storePreset, storePresetOn, save, title, marks, markedSerial, repeat,
                 savedSerial, closePosted, sampleRate, previewing, takeMarks, shown] {
        const auto& riffs = mState.riffs;
        const auto& c = riffs.capture;

        // Saved: the toast says so, and the dialog is done (guard one-shot close).
        if (riffs.savedSerial != savedSerial)
        {
            if (!*closePosted)
            {
                *closePosted = true;
                mSession.View().post([this, alive = mAlive] {
                    if (*alive)
                    {
                        CloseOverlay();
                    }
                });
            }

            return;
        }

        char text[48];
        std::snprintf(text, sizeof(text), "%.0f BPM", mRiffTempo);
        tempo->Set(text);

        for (std::size_t i = 0; i < countIn.size(); ++i)
        {
            countIn[i]->Selected(static_cast<int>(i) == mRiffCountIn);
        }

        click->Set(mRiffClick);

        const bool complete = c.phase == RiffCapture::Phase::Complete;
        const bool taking = c.phase == RiffCapture::Phase::Armed || c.phase == RiffCapture::Phase::Recording;
        record->Set(c.phase == RiffCapture::Phase::Armed       ? Tr("common.cancel")
                    : c.phase == RiffCapture::Phase::Recording ? Tr("common.stop")
                    : complete                                 ? Tr("riffs.recordAgain")
                                                               : Tr("common.record"));
        status->Set(
            guitarfx::uiclient::RiffCaptureStatus(c, sampleRate(), guitarfx::uiclient::RiffWaitingText(mState)));
        status->Colour(c.phase == RiffCapture::Phase::Recording ? mTheme.Error() : mTheme.Text());

        // A new take: the markers go back to its ends, or to where its first bar starts.
        if (c.serial != *markedSerial)
        {
            *markedSerial = c.serial;
            *marks = takeMarks();

            if (c.capturedSamples > 0 && c.barAlignOffsetSamples > 0 && c.barAlignOffsetSamples * 2 < c.capturedSamples)
            {
                marks->first = static_cast<float>(static_cast<double>(c.barAlignOffsetSamples) /
                                                  static_cast<double>(c.capturedSamples));
            }
        }

        if (c.phase == RiffCapture::Phase::Recording)
        {
            const auto fill = static_cast<float>(guitarfx::uiclient::RiffCaptureFill(c, sampleRate()));
            wave->Peaks(c.peaks, fill);
            wave->Playhead(fill);
            wave->RangeEnabled(false);
        }
        else
        {
            wave->Peaks(complete ? c.peaks : std::vector<float>{});
            wave->Playhead(-1.0f);
            wave->RangeEnabled(complete && c.hasAudio);
            wave->Range(marks->first, marks->second);
        }

        const bool hasTake = complete && c.hasAudio;

        if (const bool hasWave = hasTake || c.phase == RiffCapture::Phase::Recording;
            hasWave != shown->wave || hasTake != shown->take)
        {
            shown->wave = hasWave;
            shown->take = hasTake;
            Fill(*shown->waveSlot, hasWave ? shown->waveRows : std::make_shared<el::element>());
            Fill(*shown->takeSlot, hasTake ? shown->takeRows : std::make_shared<el::element>());
            mSession.View().layout();
            mSession.View().refresh();
        }

        const double seconds = guitarfx::uiclient::RiffCaptureSeconds(c, sampleRate());
        startText->Set(
            complete ? Tr("riffs.start", {{"marks", guitarfx::uiclient::FormatRiffSeconds(seconds * marks->first)}})
                     : std::string());
        endText->Set(complete
                         ? Tr("riffs.end", {{"marks", guitarfx::uiclient::FormatRiffSeconds(seconds * marks->second)}})
                         : std::string());
        preview->Set(previewing() ? Tr("common.stop") : Tr("common.play")).Enabled(complete && c.hasAudio && !taking);
        repeatButton->Set(*repeat);
        crop->Enabled(complete && c.hasAudio && (marks->first > 0.0f || marks->second < 1.0f));
        favourite->Set(*favouriteOn);
        storePreset->Set(*storePresetOn && !mState.activePresetId.empty());
        save->Enabled(complete && c.hasAudio && !TrimText(title->get_utf8()).empty());

        // Each control by where it was drawn: the waveform moves four times a second while a take
        // records, and the rest of the window has nothing new.
        for (el::element* e : std::initializer_list<el::element*>{
                 tempo.get(), click.get(), record.get(), status.get(), wave.get(), startText.get(), endText.get(),
                 preview.get(), repeatButton.get(), crop.get(), favourite.get(), storePreset.get(), save.get()})
        {
            mSession.Repaint(*e);
        }

        for (const auto& b : countIn)
        {
            mSession.Repaint(*b);
        }
    };

    slower->OnClick([this, sync] {
        mRiffTempo = std::clamp(std::round(mRiffTempo) - 1.0, 30.0, 300.0);
        sync();
    });
    faster->OnClick([this, sync] {
        mRiffTempo = std::clamp(std::round(mRiffTempo) + 1.0, 30.0, 300.0);
        sync();
    });
    fromMetronome->OnClick([this, sync] {
        mRiffTempo = mState.metronome.bpm;
        sync();
    });

    for (std::size_t i = 0; i < countIn.size(); ++i)
    {
        countIn[i]->OnClick([this, i, sync] {
            mRiffCountIn = static_cast<int>(i);
            sync();
        });
    }

    click->onClick = [this, sync] {
        mRiffClick = !mRiffClick;
        sync();
    };

    record->OnClick([this] {
        auto& cmd = mSession.Commands();

        switch (mState.riffs.capture.phase)
        {
        case RiffCapture::Phase::Armed:
            cmd.StopRiffCapture(true);
            break;
        case RiffCapture::Phase::Recording:
            cmd.StopRiffCapture(false);
            break;
        default:
            cmd.ArmRiffCapture(mRiffTempo, mState.metronome.timeSigNum, mState.metronome.timeSigDen, mRiffCountIn,
                               mRiffClick);
            break;
        }
    });

    wave->onRange = [this, marks, repeat, lastRegionSend, sync, previewing](float start, float end, bool done) {
        const bool startMoves = start != marks->first;
        *marks = {start, end};
        // A preview playing follows the end marker, at most every 80 ms while it moves. It plays
        // from a moved start at once, so that waits for the marker to be let go.
        const double now = guitarfx::uiclient::LooperClockNow();

        if (previewing() && (done || (!startMoves && now - *lastRegionSend >= 0.08)))
        {
            *lastRegionSend = now;
            mSession.Commands().SetRiffPreviewRegion(start, end, *repeat);
        }

        sync();
    };
    preview->OnClick([this, marks, repeat, previewing] {
        if (previewing())
        {
            mSession.Commands().StopDemo();
        }
        else
        {
            mSession.Commands().PreviewCapturedRiff(marks->first, marks->second, *repeat);
        }
    });
    repeatButton->onClick = [this, marks, repeat, sync, previewing] {
        *repeat = !*repeat;

        if (previewing())
        {
            mSession.Commands().SetRiffPreviewRegion(marks->first, marks->second, *repeat);
        }

        sync();
    };
    crop->OnClick([this, marks] { mSession.Commands().TrimCapturedRiff(marks->first, marks->second); });
    favourite->onClick = [favouriteOn, sync] {
        *favouriteOn = !*favouriteOn;
        sync();
    };
    storePreset->onClick = [this, storePresetOn, sync] {
        if (!mState.activePresetId.empty())
        {
            *storePresetOn = !*storePresetOn;
            sync();
        }
    };

    *keepTake = [this, title, tags, favouriteOn, storePresetOn, marks, appendRiffId, sampleRate] {
        const auto& c = mState.riffs.capture;
        const auto name = TrimText(title->get_utf8());

        if (name.empty() || c.phase != RiffCapture::Phase::Complete || !c.hasAudio)
        {
            return;
        }

        guitarfx::uiclient::UiCommands::RiffSave riff;
        riff.riffId = appendRiffId;
        riff.title = name;
        riff.tags = guitarfx::uiclient::SplitRiffList(tags->get_utf8());
        riff.favorite = *favouriteOn;
        riff.tempoBpm = mRiffTempo > 0.0 ? mRiffTempo : (c.tempoBpm > 0.0 ? c.tempoBpm : 120.0);
        riff.timeSigNum = c.timeSigNum;
        riff.timeSigDen = c.timeSigDen;
        // Bars from the markers, as the web UI counts them.
        const double barSeconds = 60.0 / riff.tempoBpm * (4.0 / std::max(1, riff.timeSigDen)) * riff.timeSigNum;
        const double seconds = guitarfx::uiclient::RiffCaptureSeconds(c, sampleRate()) * (marks->second - marks->first);
        riff.bars = barSeconds > 0.0 ? std::max(1, static_cast<int>(std::lround(seconds / barSeconds))) : c.bars;
        riff.hasPreset = true;
        riff.presetId = *storePresetOn ? mState.activePresetId : std::string{};
        riff.presetName = (*storePresetOn && mState.activePreset) ? mState.activePreset->name : std::string{};

        if (marks->first > 0.0001f || marks->second < 0.9999f)
        {
            riff.hasTrim = true;
            riff.trimStartRatio = marks->first;
            riff.trimEndRatio = marks->second;
        }

        mSession.Commands().SaveRiffTake(riff);
    };
    save->OnClick([keepTake] { (*keepTake)(); });
    title->on_text = [sync](std::string_view) { sync(); };
    title->on_escape = leave;
    tags->on_escape = leave;

    std::vector<Ptr> countRow{FixedWidth(80, label(TrUpper("common.countIn")))};

    for (const auto& b : countIn)
    {
        countRow.push_back(b);
        countRow.push_back(HGap(4));
    }

    countRow.push_back(HGap(12));
    countRow.push_back(Middle(click));
    countRow.push_back(Stretch());

    shown->waveRows = Col({VGap(8), wave});
    shown->takeRows =
        Col({VGap(4), FixedHeight(18, Row({startText, Stretch(), endText})), VGap(6),
             FixedHeight(34, Row({preview, HGap(6), Middle(repeatButton), HGap(6), crop, Stretch()})), VGap(12),
             FixedHeight(18, label(TrUpper("common.save"))),
             FixedHeight(40, Row({PadXY(0, 2, el::share(std::move(titleElement))), HGap(8), Middle(favourite)})),
             FixedHeight(40, PadXY(0, 2, el::share(std::move(tagsElement)))), VGap(2),
             FixedHeight(26, Row({Middle(storePreset), Stretch()}))});
    ShowDialog(
        {.title = editing != nullptr ? Tr("riffs.editRiffTake") : Tr("common.newRiff"),
         .body = Col({FixedHeight(34, Row({FixedWidth(80, label(TrUpper("common.tempo"))), slower, HGap(4),
                                           FixedWidth(80, tempo), HGap(4), faster, HGap(8), fromMetronome, Stretch()})),
                      VGap(4), FixedHeight(34, Row(countRow)), VGap(10),
                      FixedHeight(36, Row({record, HGap(12), status})), shown->waveSlot, shown->takeSlot}),
         .actions = {close, save},
         .width = 640.0f,
         .height = 700.0f,
         .fitsBody = true,
         .padY = 14.0f,
         .onClose = leave});

    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Riffs, sync));
    // The input chosen and the devices, which the line beside Record names.
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::GlobalChain, sync));
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Device, sync));
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Demo, sync));
    // Closed while counting in or recording: the take is dropped, as in the web UI; a preview of
    // it stops too.
    mOnOverlayClosed = [this, previewing] {
        const auto phase = mState.riffs.capture.phase;

        if (phase == RiffCapture::Phase::Armed || phase == RiffCapture::Phase::Recording)
        {
            mSession.Commands().StopRiffCapture(true);
        }

        if (previewing())
        {
            mSession.Commands().StopDemo();
        }
    };
    sync();

    if (arm)
    {
        commands.ArmRiffCapture(mRiffTempo, mState.metronome.timeSigNum, mState.metronome.timeSigDen, mRiffCountIn,
                                mRiffClick);
    }
}

void Shell::OpenRiffLibrary()
{
    // The library is the Jam page's Riff Library section, as the web's (BuildRiffSection).
    CloseOverlay();
    mJamSection = JamSection::Riffs;
    mSession.Commands().GetRiffLibrary();
    mJamSignature.clear();
    ShowPage(Page::Jam);
    Mark(kPage);
}

std::string Shell::RiffSectionSignature() const
{
    const auto& riffs = mState.riffs;
    const bool useRiffPreset = frame::BoolSetting(mState.appSettings, frame::kRiffUsePresetSetting, false);
    std::string s = mState.demo.previewId + (mState.demo.playing ? "|p" : "|-") + (RiffLooperOn() ? "|L" : "|-") +
                    (riffs.known ? "|k" : "|-") + (useRiffPreset ? "|P" : "|-") + "|f" + std::to_string(mRiffFilter) +
                    "|q" + mRiffQuery + "|tags" + JoinList(mRiffTags);

    for (const auto& r : riffs.riffs)
    {
        const auto* t = r.PreferredTake();
        s += "|" + r.id + r.title + (r.favorite ? "*" : "") + (r.used ? "u" : "") + r.usedSongTitle +
             std::to_string(r.takes.size()) + JoinList(r.categories) + JoinList(r.tags) + r.notes;

        if (t != nullptr)
        {
            s += "|" + std::to_string(t->bars) + "|" + std::to_string(static_cast<int>(std::lround(t->tempoBpm * 10))) +
                 "|" + std::to_string(t->timeSigNum) + "/" + std::to_string(t->timeSigDen) + "|" +
                 std::to_string(static_cast<int>(std::lround(t->durationSec * 100))) + "|" + t->presetId + "|" +
                 t->presetName;
        }
    }

    return s;
}

bool Shell::RiffLooperOn() const
{
    return guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::Recording) &&
           mState.looper.available;
}

Ptr Shell::BuildRiffRows()
{
    // The web's Saved Riffs list (riffLibrary.ts): each riff is a clean card with Play/Stop on the
    // left, title + metrics + optional tags/notes in the middle, and themed IconButtons on the right.
    const auto& riffs = mState.riffs;
    const bool looperOn = RiffLooperOn();
    std::vector<Ptr> rows;

    const auto toLower = [](std::string text) {
        std::transform(text.begin(), text.end(), text.begin(),
                       [](unsigned char ch) { return static_cast<char>(std::tolower(ch)); });
        return text;
    };
    const std::string query = toLower(TrimText(mRiffQuery));

    const auto matches = [&](const guitarfx::uiclient::Riff& riff) {
        if (mRiffFilter == 1 && !riff.favorite)
        {
            return false;
        }

        if (mRiffFilter == 2 && riff.used)
        {
            return false;
        }

        if (!riff_edit_detail::RiffHasAllTags(riff, mRiffTags))
        {
            return false;
        }

        if (query.empty())
        {
            return true;
        }

        if (toLower(riff.title).find(query) != std::string::npos ||
            toLower(riff.notes).find(query) != std::string::npos)
        {
            return true;
        }

        for (const auto& tag : riff.tags)
        {
            if (toLower(tag).find(query) != std::string::npos)
            {
                return true;
            }
        }

        for (const auto& cat : riff.categories)
        {
            if (toLower(cat).find(query) != std::string::npos)
            {
                return true;
            }
        }

        if (const auto* take = riff.PreferredTake();
            take != nullptr && toLower(take->presetName).find(query) != std::string::npos)
        {
            return true;
        }

        return false;
    };

    if (riffs.riffs.empty())
    {
        const std::string title = riffs.known ? Tr("riffs.noRiffsYet") : Tr("riffs.loadingRiffs");
        const std::string subtitle = riffs.known ? Tr("riffs.clickNewRiffToRecord") : "";
        return EmptyState(title, subtitle, PageRoom());
    }

    int shown = 0;

    for (const auto& riff : riffs.riffs)
    {
        if (!matches(riff))
        {
            continue;
        }

        ++shown;
        const auto* take = riff.PreferredTake();
        const std::string takeId = take != nullptr ? take->id : std::string();
        const bool playing = !takeId.empty() && mState.demo.playing && mState.demo.previewId == takeId;

        // ── Left: Play / Stop button ──
        auto play = std::make_shared<IconButton>(mTheme, mIcons, playing ? "ui-stop" : "ui-play",
                                                 playing ? IconButton::Look::Accent : IconButton::Look::Soft);
        play->Size(34, 34).IconSize(14).Lit(playing).Disabled(takeId.empty());
        play->AccessName(playing ? Tr("common.stopPreview") : Tr("common.previewRiff"));
        play->onClick = [this, takeId, playing] {
            if (playing)
            {
                mSession.Commands().StopDemo();
            }
            else
            {
                const bool usePreset = frame::BoolSetting(mState.appSettings, frame::kRiffUsePresetSetting, false);
                mSession.Commands().PreviewRiffTake(takeId, usePreset);
            }
        };

        // ── Middle: title, take summary + status, and optional tags/notes ──
        auto name = std::make_shared<Text>(mTheme, riff.title, 13.0f, Weight::SemiBold);
        name->Colour(mTheme.Ink());

        std::string metaLine =
            take != nullptr ? guitarfx::uiclient::RiffTakeSummary(*take) : std::string(Tr("riffs.noTakes"));

        if (riff.takes.size() > 1)
        {
            metaLine += Tr("common.takes", {{"count", riff.takes.size()}});
        }

        if (riff.used)
        {
            metaLine += riff.usedSongTitle.empty() ? Tr("riffs.used3")
                                                   : Tr("riffs.used4", {{"usedSongTitle", riff.usedSongTitle}});
        }

        if (take != nullptr && !take->presetName.empty())
        {
            metaLine += " \xC2\xB7 " + take->presetName;
        }

        auto meta = std::make_shared<Text>(mTheme, metaLine, 11.0f);
        meta->Colour(mTheme.TextSecondary());

        std::vector<Ptr> infoLines{FixedHeight(19, name), FixedHeight(16, meta)};

        std::string extraLine;

        if (!riff.categories.empty())
        {
            extraLine += JoinList(riff.categories);
        }

        if (!riff.tags.empty())
        {
            extraLine += (extraLine.empty() ? "" : " \xC2\xB7 ") + JoinList(riff.tags);
        }

        if (!TrimText(riff.notes).empty())
        {
            extraLine += (extraLine.empty() ? "" : " \xC2\xB7 ") + TrimText(riff.notes);
        }

        if (!extraLine.empty())
        {
            auto extra = std::make_shared<Text>(mTheme, extraLine, 10.5f);
            extra->Colour(mTheme.TextMuted());
            infoLines.push_back(FixedHeight(15, extra));
        }

        // ── Right: app-styled IconButtons (Favourite, Used, Looper, Edit, Delete) ──
        auto toolBtn = [this](const std::string& icon, const std::string& tip, std::function<void()> onClick) {
            auto b = std::make_shared<IconButton>(mTheme, mIcons, icon, IconButton::Look::Tool);
            b->Size(30, 30).IconSize(14);
            b->AccessName(tip);
            b->onClick = std::move(onClick);
            return b;
        };

        auto heart =
            toolBtn(riff.favorite ? "ui-heart-filled" : "ui-heart",
                    riff.favorite ? Tr("riffs.removeFromFavouritesAlsoRemoves") : Tr("riffs.addToFavouritesAlsoMakes"),
                    [this, id = riff.id, on = riff.favorite] { mSession.Commands().SetRiffFavorite(id, !on); });

        if (riff.favorite)
        {
            heart->Ink(mTheme.PresetFavorite());
        }

        auto used = toolBtn("ui-check-circle", riff.used ? Tr("riffs.markAsUnused") : Tr("common.markAsUsed"),
                            [this, id = riff.id, on = riff.used] { mSession.Commands().MarkRiffUsed(id, !on); });

        if (riff.used)
        {
            used->Lit(true);
        }

        auto edit =
            toolBtn("ui-edit", Tr("riffs.editRiff"), [this, id = riff.id, takeId] { OpenRiffEdit(id, takeId); });

        auto remove = toolBtn("ui-trash", Tr("common.deleteRiff"), [this, id = riff.id, titleText = riff.title] {
            OpenConfirm(Tr("common.deleteRiff"), Tr("riffs.deleteAndAllOfIts", {{"titleText", titleText}}),
                        Tr("common.delete"), [this, id] { mSession.Commands().DeleteRiff(id); });
        });

        std::vector<Ptr> actions{Middle(heart), HGap(2), Middle(used)};

        if (looperOn)
        {
            auto loop = toolBtn("ui-loop", Tr("riffs.addToLooper"),
                                [this, takeId] { mSession.Commands().AddRiffAsLooperLayer(takeId); });
            loop->Disabled(takeId.empty());
            actions.push_back(HGap(2));
            actions.push_back(Middle(loop));
        }

        actions.push_back(HGap(2));
        actions.push_back(Middle(edit));
        actions.push_back(HGap(2));
        actions.push_back(Middle(remove));

        const el::color cardBg = playing ? mTheme.Accent().opacity(0.10f) : mTheme.Card();
        auto cardBody =
            Row({Middle(play), HGap(12), Middle(Col(std::move(infoLines))), HGap(8), Row(std::move(actions))});
        rows.push_back(Rounded(cardBg, 8.0f, Pad(12, 10, 12, 10, std::move(cardBody))));
        rows.push_back(VGap(8));
    }

    if (shown == 0)
    {
        return EmptyState(Tr("riffs.noMatchingRiffs"), Tr("riffs.tryClearingYourSearchTags"), PageRoom());
    }

    return Col(std::move(rows));
}

void Shell::ImportRiffAudio()
{
    // The web imports a file dropped on the page into the current take (importRiffWav), then asks
    // to save it; here the host's file browser picks it, and once the engine has made it the
    // pending take New Riff opens on it to trim and save (the Topic::Riffs feed, Shell.cpp).
    if (mState.riffs.capture.tempoBpm > 0.0)
    {
        mRiffTempo = mState.riffs.capture.tempoBpm;
    }
    else if (mRiffTempo <= 0.0)
    {
        mRiffTempo = mState.metronome.bpm;
    }

    mRiffImportSerial = mState.riffs.capture.serial;
    mRiffImportWaiting = true;
    mSession.Commands().BrowseRiffImportFile(mRiffTempo, mState.metronome.timeSigNum, mState.metronome.timeSigDen);
}
} // namespace nanoq::ui
