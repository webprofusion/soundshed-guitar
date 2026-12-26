// The metronome, drawn as the web UI's metronome card (metronome-modal.html, css/modals/metronome.css):
// the tempo in large figures with its arrows, the round transport button in the middle and TAP; the
// beat strip, which is both the accent editor and the beat display; the running state with a hint
// under it; then the meter, rhythm and sound pickers, and the volume and pan knobs. It stays open
// while the player plays, so it is patched in place from the engine's feeds rather than rebuilt.

#include "ui/performance/MetronomeWidgets.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/Instruments.h"
#include "uiclient/Metronome.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>

namespace nanoq::ui
{
using guitarfx::uiclient::Topic;
using namespace metronome;

namespace
{
constexpr double kMinVolumeDb = -60.0;
constexpr double kMaxVolumeDb = 12.0; // the engine's range (MetronomeSupport.h)
constexpr double kDefaultVolumeDb = -12.0;
constexpr auto kPulse = std::chrono::milliseconds(120); // how long a beat stays lit, as the web UI's

std::string Fixed(double value, int decimals)
{
    char text[64];
    std::snprintf(text, sizeof(text), "%.*f", decimals, value);
    return text;
}

/// "C", "40 L", "25 R": the pan as the web UI's knob writes it.
std::string PanText(double pan)
{
    if (std::abs(pan) < 0.01)
    {
        return "C";
    }

    return std::to_string(std::lround(std::abs(pan) * 100.0)) + (pan < 0.0 ? " L" : " R");
}

char NextLevel(char level)
{
    // accent -> medium -> normal -> silent, as a click on a beat steps it.
    switch (level)
    {
    case 'H':
        return 'M';
    case 'M':
        return 'L';
    case 'L':
        return 'S';
    default:
        return 'H';
    }
}

int TicksPerBeat(const guitarfx::uiclient::MetronomeState& m)
{
    for (const auto& [id, ticks] : m.subdivisions)
    {
        if (id == m.subdivision)
        {
            return std::clamp(ticks, 1, 8);
        }
    }

    return 1;
}

/// A small muted capital label over a control (.metronome-label).
std::shared_ptr<Text> Label(const Theme& theme, const std::string& text)
{
    auto label = std::make_shared<Text>(theme, Upper(text), 11.0f, Weight::SemiBold);
    label->Colour(theme.TextMuted());
    return label;
}
} // namespace

void Shell::OpenMetronome()
{
    using guitarfx::uiclient::ClampBpm;
    auto& commands = mSession.Commands();
    // The web UI's compact layout puts the pickers and knobs in two rows, and closes the gaps up.
    const bool compact = !mWide;
    const float gap = compact ? 10.0f : 18.0f;

    auto setBpm = [&commands](double bpm) { commands.SetMetronomeBpm(ClampBpm(bpm)); };

    // ── The header: whose tempo it is, while it is the host's ──
    auto source = std::make_shared<Text>(mTheme, TrUpper("metronome.hostTempo"), 11.0f, Weight::Medium);
    source->Colour(mTheme.ModalTextMuted()).Fixed(true);

    // ── Volume, time signature, sound and pan ──
    auto volume = std::make_shared<ParamKnob>(mTheme, Tr("common.volume"));
    volume->AccessName(Tr("common.clickVolume"));
    volume->onChange = [&commands, weakVol = std::weak_ptr<ParamKnob>(volume)](double v) {
        const double db = std::round((kMinVolumeDb + v * (kMaxVolumeDb - kMinVolumeDb)) * 10.0) / 10.0;

        if (const auto knob = weakVol.lock())
        {
            knob->SetValueText(Fixed(db, 1) + " dB");
        }

        commands.SetMetronomeVolume(db);
    };
    volume->onReset = [&commands] { commands.SetMetronomeVolume(kDefaultVolumeDb); };

    auto pan = std::make_shared<ParamKnob>(mTheme, Tr("common.pan"));
    pan->onChange = [&commands, weakPan = std::weak_ptr<ParamKnob>(pan)](double v) {
        const double value = std::round((v * 2.0 - 1.0) * 100.0) / 100.0;

        if (const auto knob = weakPan.lock())
        {
            knob->SetValueText(PanText(value));
        }

        commands.SetMetronomePan(value);
    };
    pan->onReset = [&commands] { commands.SetMetronomePan(0.0); };

    // The meter: simple meters in one column, compound ones and the odd meters' groupings in the
    // other, as the web UI's.
    auto meter = std::make_shared<PickerField>(mTheme, mIcons);
    meter->AccessName(Tr("common.timeSignature2"));
    meter->onClick = [this, weakMeter = std::weak_ptr<PickerField>(meter)] {
        const auto field = weakMeter.lock();

        if (!field)
        {
            return;
        }

        std::vector<std::vector<MenuItem>> columns(2);

        for (const auto& option : guitarfx::uiclient::TimeSignatures())
        {
            const auto& s = mState.metronome;
            columns[option.compound ? 1 : 0].push_back(
                {option.label,
                 s.timeSigNum == option.num && s.timeSigDen == option.den && s.grouping == option.grouping, false,
                 [this, option] {
                     mSession.Commands().SetMetronomeTimeSignature(option.num, option.den, option.grouping);
                 }});
        }

        OpenDropdownColumns(field->Bounds(), std::move(columns), std::max(120.0f, field->Bounds().width() * 0.6f));
    };

    auto sound = std::make_shared<PickerField>(mTheme, mIcons);
    sound->AccessName(Tr("metronome.sound"));
    sound->onClick = [this, weakSound = std::weak_ptr<PickerField>(sound)] {
        const auto field = weakSound.lock();

        if (!field)
        {
            return;
        }

        std::vector<MenuItem> items;

        for (const auto& [id, label] : mState.metronome.clickTypes)
        {
            items.push_back({label, id == mState.metronome.clickType, false,
                             [this, id = id] { mSession.Commands().SetMetronomeClickType(id); }});
        }

        OpenDropdown(field->Bounds(), std::move(items), std::max(160.0f, field->Bounds().width()));
    };

    // ── The tempo, TAP, the rhythm and the transport ──
    auto readout = std::make_shared<TempoReadout>(mTheme);
    readout->onWheel = [this, setBpm](int steps, bool coarse) {
        setBpm(mState.metronome.bpm + steps * (coarse ? 10.0 : 1.0));
    };
    // A tempo typed in where it shows, as the web UI's number field takes one.
    readout->editText = [this] { return Fixed(ClampBpm(mState.metronome.bpm), 0); };
    readout->onTyped = [setBpm](const std::string& text) {
        try
        {
            const double v = std::stod(text);

            if (std::isfinite(v))
            {
                setBpm(v);
            }
        }
        catch (...)
        {
            // Not a number: the tempo stays as it was.
        }
    };

    auto up = std::make_shared<TempoArrow>(mTheme, true);
    auto down = std::make_shared<TempoArrow>(mTheme, false);
    up->onStep = [this, setBpm](bool coarse) { setBpm(mState.metronome.bpm + (coarse ? 10.0 : 1.0)); };
    down->onStep = [this, setBpm](bool coarse) { setBpm(mState.metronome.bpm - (coarse ? 10.0 : 1.0)); };

    auto tapTempo = std::make_shared<guitarfx::uiclient::TapTempo>();
    auto tap = std::make_shared<RoundButton>(mTheme, mIcons, 62.0f, Tr("common.tap"));
    tap->onClick = [setBpm, tapTempo] {
        if (const auto bpm = tapTempo->Tap(UiSession::Now()))
        {
            setBpm(*bpm);
        }
    };

    auto rhythm = std::make_shared<PickerField>(mTheme, mIcons);
    rhythm->AccessName(Tr("common.rhythm"));
    rhythm->onClick = [this, weakRhythm = std::weak_ptr<PickerField>(rhythm)] {
        const auto field = weakRhythm.lock();

        if (!field)
        {
            return;
        }

        std::vector<MenuItem> items;

        for (const auto& [id, ticks] : mState.metronome.subdivisions)
        {
            items.push_back({id, id == mState.metronome.subdivision, false,
                             [this, id = id] { mSession.Commands().SetMetronomeSubdivision(id); }});
        }

        OpenDropdown(field->Bounds(), std::move(items), std::max(130.0f, field->Bounds().width()));
    };

    auto play = std::make_shared<RoundButton>(mTheme, mIcons, 64.0f, "");
    play->onClick = [this, &commands] { commands.SetMetronomeEnabled(!mState.metronome.enabled); };

    // ── The beats, and the running state ──
    auto beats = std::make_shared<BeatStrip>(mTheme);
    beats->onBeat = [this](std::size_t beat) {
        auto next = mState.metronome.beatPattern;

        if (beat < next.size())
        {
            next[beat] = NextLevel(next[beat]);
            mSession.Commands().SetMetronomeBeatPattern(next);
        }
    };

    auto status = std::make_shared<Text>(mTheme, Tr("common.stopped"), metrics::kSmallText);
    status->Colour(mTheme.TextSecondary());
    auto hint = std::make_shared<Text>(mTheme, Tr("metronome.clickABeatToCycle"), 11.0f);
    hint->Colour(mTheme.TextMuted()).Fixed(true);

    // ── Layout ──
    const auto view = ViewSize();
    const float width = std::min(760.0f, std::max(360.0f, view.x - 48.0f));
    const float inner = width - 44.0f;

    // The knobs and the drop-downs hang from the top of their row, so the knobs' names and the
    // drop-downs' labels read along one line (centred, the 63 px knobs floated above them).
    auto picker = [this](const std::string& name, Ptr field) {
        return Col({FixedHeight(14, Middle(Label(mTheme, name))), VGap(8), FixedHeight(32, std::move(field)),
                    std::make_shared<el::element>()});
    };
    auto knobCell = [](Ptr knob) {
        return Col({VGap(3), Row({Stretch(), std::move(knob), Stretch()}), std::make_shared<el::element>()});
    };

    constexpr float kSettingsRow = 66.0f;
    Ptr settings;

    if (compact)
    {
        const float column = (inner - gap) * 0.5f;
        const float half = (column - 4.0f) * 0.5f;
        settings =
            Col({FixedHeight(kSettingsRow, Row({FixedWidth(column, picker(Tr("common.timeSignature"), meter)),
                                                HGap(gap), FixedWidth(column, picker(Tr("common.rhythm"), rhythm))})),
                 VGap(gap),
                 FixedHeight(kSettingsRow,
                             Row({FixedWidth(column, picker(Tr("metronome.sound"), sound)), HGap(gap),
                                  FixedWidth(half, knobCell(volume)), HGap(4), FixedWidth(half, knobCell(pan))}))});
    }
    else
    {
        constexpr float kKnob = 72.0f;
        const float column = (inner - 4.0f * gap - 2.0f * kKnob) / 3.0f;
        settings = FixedHeight(kSettingsRow,
                               Row({FixedWidth(column, picker(Tr("common.timeSignature"), meter)), HGap(gap),
                                    FixedWidth(column, picker(Tr("common.rhythm"), rhythm)), HGap(gap),
                                    FixedWidth(column, picker(Tr("metronome.sound"), sound)), HGap(gap),
                                    FixedWidth(kKnob, knobCell(volume)), HGap(gap), FixedWidth(kKnob, knobCell(pan))}));
    }

    auto divider = FixedHeight(1, Fill(mTheme.BorderStrong().opacity(0.6f), std::make_shared<el::element>()));

    // Touch sizes: the arrows are hit over 40 by 40 each, one on the other.
    const bool touch = metrics::Touch();
    auto arrows = touch ? Middle(FixedHeight(80, Col({FixedHeight(40, up), FixedHeight(40, down)})))
                        : Middle(FixedHeight(54, Col({FixedHeight(24, up), VGap(6), FixedHeight(24, down)})));
    constexpr float kTempo = 150.0f;
    auto tempo = FixedWidth(kTempo, Middle(Col({FixedHeight(13, Middle(Label(mTheme, "BPM"))), VGap(touch ? 2 : 12),
                                                FixedHeight(touch ? 80 : 58, Row({FixedWidth(touch ? 40 : 28, arrows),
                                                                                  HGap(touch ? 0 : 12), readout}))})));
    // Play in the middle, the tempo and TAP either side of it in equal rooms where they fit.
    constexpr float kTempoRow = 84.0f;
    auto tempoRow =
        FixedHeight(kTempoRow, compact ? Row({tempo, Stretch(), Middle(play), Stretch(), Middle(tap)})
                                       : Row({Stretch(), tempo, HGap(28), Middle(play), HGap(28),
                                              FixedWidth(kTempo, Row({Middle(tap), Stretch()})), Stretch()}));

    std::vector<Ptr> footer{Stretch(status)};

    if (!compact)
    {
        footer.push_back(hint);
    }

    const float settingsHeight = compact ? kSettingsRow * 2.0f + gap : kSettingsRow;
    const float bodyHeight = kTempoRow + gap + 46.0f + gap + 16.0f + gap + 1.0f + gap + settingsHeight;
    auto body = Col({tempoRow, VGap(gap), FixedHeight(46, beats), VGap(gap), FixedHeight(16, Middle(Row(footer))),
                     VGap(gap), divider, VGap(gap), settings});

    // ── Keeping it current ──
    auto sync = [this, source, volume, pan, meter, sound, readout, up, down, tap, rhythm, play, beats, status] {
        const auto& s = mState.metronome;
        const bool editable = s.editable;
        source->Set(s.source == "host" ? TrUpper("metronome.hostTempo") : std::string());
        volume->Update((s.volumeDb - kMinVolumeDb) / (kMaxVolumeDb - kMinVolumeDb), Fixed(s.volumeDb, 1) + " dB");
        pan->Update((s.pan + 1.0) / 2.0, PanText(s.pan));
        meter->Set(guitarfx::uiclient::DescribeTimeSignature(s.timeSigNum, s.timeSigDen, s.grouping));
        meter->Enabled(editable);
        std::string soundLabel = s.clickType;

        for (const auto& [id, label] : s.clickTypes)
        {
            if (id == s.clickType)
            {
                soundLabel = label;
            }
        }

        sound->Set(soundLabel);
        sound->Enabled(editable && !s.clickTypes.empty());
        readout->Set(Fixed(ClampBpm(s.bpm), 0), editable);
        rhythm->Set(s.subdivision.empty() ? "1/4" : s.subdivision);
        rhythm->Enabled(editable);
        play->Icon(s.enabled ? "ui-stop" : "ui-play");
        play->Active(s.enabled);
        status->Set(s.enabled ? Tr("metronome.running") : Tr("common.stopped"));

        for (auto* b : std::initializer_list<Pressable*>{up.get(), down.get(), tap.get(), play.get()})
        {
            b->Enabled(editable);
        }

        beats->Set(s.beatPattern, guitarfx::uiclient::GroupHeads(s.timeSigNum, s.timeSigDen, s.grouping),
                   TicksPerBeat(s), editable);

        if (!s.enabled)
        {
            beats->Light(-1);
        }

        for (const Ptr& e : std::initializer_list<Ptr>{source, volume, pan, meter, sound, readout, up, down, tap,
                                                       rhythm, play, beats, status})
        {
            mSession.Repaint(*e);
        }
    };

    // The beat just played is lit for a moment; a later beat, or the next, takes over.
    auto pulse = [this, beats, counter = std::make_shared<unsigned>(mState.metronome.beatCounter)] {
        const auto& s = mState.metronome;

        if (s.beatCounter == *counter || !s.enabled)
        {
            return;
        }

        *counter = s.beatCounter;
        const unsigned lit = s.beatCounter;
        beats->Light(s.beatIndex);
        mSession.Repaint(*beats);
        mSession.View().post(
            kPulse, [this, alive = std::weak_ptr<bool>(mAlive), strip = std::weak_ptr<BeatStrip>(beats), counter, lit] {
                const auto shown = strip.lock();

                if (alive.lock() && shown && *counter == lit)
                {
                    shown->Light(-1);
                    mSession.Repaint(*shown);
                }
            });
    };

    ShowDialog({.title = Tr("common.metronome"),
                .body = body,
                .headerExtras = {source},
                .width = width,
                .height = kDialogHeaderHeight + 40.0f + bodyHeight,
                .padX = 22.0f,
                .padY = 20.0f});

    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Metronome, sync));
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::MetronomeBeat, pulse));
    sync();
}
} // namespace nanoq::ui
