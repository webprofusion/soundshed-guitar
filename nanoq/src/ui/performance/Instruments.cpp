// The tuner: a dialog that stays open while the player plays, so what it shows is patched in
// place from the engine's feed rather than rebuilt. The metronome is in Metronome.cpp.

#include "ui/dialogs/DialogChrome.h"
#include "ui/input/AccessBridge.h"
#include "ui/Drawn.h"
#include "ui/performance/IntonationPanel.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "ui/widgets/Scaled.h"
#include "uiclient/Instruments.h"
#include "uiclient/Intonation.h"

#include <elements/support/text_utils.hpp>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>

namespace nanoq::ui
{
using guitarfx::uiclient::Topic;

namespace
{
using cycfi::artist::canvas;

std::string Fixed(double value, int decimals)
{
    char text[64];
    std::snprintf(text, sizeof(text), "%.*f", decimals, value);
    return text;
}

void DrawText(canvas& cnv, const std::string& text, const el::font_descr& font, el::color colour, el::point at,
              int align)
{
    auto state = cnv.new_state();
    cnv.font(font);
    cnv.fill_style(colour);
    cnv.text_align(align);
    cnv.fill_text(text, at);
}
} // namespace

// ── The tuner ───────────────────────────────────────────────────────────────────

namespace
{
// The flat and sharp marks' colour, and the in-tune tick's (tuner.ts).
const el::color kOffPitch = el::rgba(0xe0, 0x78, 0x48, 255);
const el::color kInTune = el::rgba(0x40, 0xc0, 0x80, 255);

// Hz or cents, kept while the app runs, as the web UI keeps its choice for the session.
bool gTunerShowsHz = false;

// The intonation check: whether it shows, and what it has measured, kept while the app runs as
// the web UI keeps them (tunerIntonationView.ts).
bool gTunerIntonation = false;

guitarfx::uiclient::intonation::IntonationTest& Intonation()
{
    static guitarfx::uiclient::intonation::IntonationTest test;
    return test;
}

} // namespace

/// The tuner's display (tuner-modal.html, css/modals/tuner.css): -50 and +50 either side of
/// the flat or sharp mark and the reading in cents or Hz; the puck sliding along its track
/// over the in-tune ring, green when in tune; and the note between its neighbours.
class TunerFace final : public el::element, public Drawn, public AccessStatic
{
  public:
    static constexpr float kHeight = 300.0f;
    /// Under the intonation panel, with the gaps closed up, so the panel's buttons stay in view.
    static constexpr float kCompactHeight = 236.0f;

    explicit TunerFace(const Theme& theme, bool compact = false) : mTheme(theme), mCompact(compact)
    {
    }

    [[nodiscard]] float Height() const
    {
        return mCompact ? kCompactHeight : kHeight;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{300.0f, Height()}, {el::full_extent, Height()}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const auto& r = mReading;

        // The cents row: -50, the mark, the reading, +50, spread across.
        const float rowY = b.top + (mCompact ? 24.0f : 30.0f + 12.0f);
        const float inner = b.width() - 60.0f;
        const auto at = [&](float fraction) { return b.left + 30.0f + inner * fraction; };
        const auto marker = Font(Weight::Regular).size(14.0f);
        DrawText(cnv, "-50", marker, mTheme.ModalTextMuted(), {at(0.0f), rowY}, canvas::left | canvas::middle);
        DrawText(cnv, "+50", marker, mTheme.ModalTextMuted(), {at(1.0f), rowY}, canvas::right | canvas::middle);

        if (r.detected)
        {
            const el::point mark{at(1.0f / 3.0f), rowY};

            if (r.inTune)
            {
                cnv.stroke_style(kInTune);
                cnv.line_width(2.5f);
                cnv.line_cap(canvas::round);
                cnv.line_join(canvas::round_join);
                cnv.begin_path();
                cnv.move_to(mark.x - 7.0f, mark.y);
                cnv.line_to(mark.x - 2.0f, mark.y + 5.0f);
                cnv.line_to(mark.x + 7.0f, mark.y - 5.0f);
                cnv.stroke();
            }
            else
            {
                DrawText(cnv, r.cents < 0.0 ? "<" : ">", Font(Weight::SemiBold).size(18.0f), kOffPitch, mark,
                         canvas::center | canvas::middle);
            }
        }

        if (r.detected)
        {
            const std::string reading = gTunerShowsHz ? Tr("common.hz", {{"value", Fixed(r.frequency, 1)}})
                                                      : (r.cents >= 0.0 ? "+" : "") + Fixed(r.cents, 1);
            DrawText(cnv, reading, Font(Weight::Regular).size(18.0f), mTheme.ModalTextSecondary(),
                     {at(2.0f / 3.0f), rowY}, canvas::center | canvas::middle);
        }

        // The track: a line, the in-tune ring at its middle, and the puck at the reading.
        const float trackY = mCompact ? rowY + 62.0f : b.top + 30.0f + 24.0f + 20.0f + 40.0f;
        const float left = b.left + 60.0f, right = b.right - 60.0f;
        cnv.fill_style(mTheme.ModalRule());
        cnv.fill_rect(el::rect{left, trackY - 1.0f, right, trackY + 1.0f});
        constexpr float kPuck = 28.5f;
        cnv.stroke_style(mTheme.ModalBorder());
        cnv.line_width(3.0f);
        cnv.add_circle(cycfi::artist::circle({(left + right) * 0.5f, trackY}, kPuck));
        cnv.stroke();

        // The puck slides to the reading (.tuner-puck's left 0.15 s ease-out) rather than jumping:
        // it closes most of the way in that time and is drawn again until it is there.
        const float target = static_cast<float>(r.detected ? r.needle : 0.5);
        const double now = UiSession::Now();
        const float dt = static_cast<float>(std::clamp(now - mShownAt, 0.0, 0.1));
        mShownAt = now;
        mShown += (target - mShown) * (1.0f - std::exp(-dt / 0.05f));

        if (std::abs(target - mShown) > 0.001f)
        {
            RepaintSoon(b);
        }
        else
        {
            mShown = target;
        }

        const float x = left + (right - left) * mShown;
        const el::color fill = !r.detected ? mTheme.ModalRule().opacity(0.5f)
                               : r.inTune  ? mTheme.Success()
                                           : mTheme.Accent();
        cnv.fill_style(fill);
        cnv.add_circle(cycfi::artist::circle({x, trackY}, kPuck));
        cnv.fill();
        cnv.stroke_style(mTheme.ModalRaised());
        cnv.add_circle(cycfi::artist::circle({x, trackY}, kPuck));
        cnv.stroke();

        // The note, between the semitones below and above; with a string set for the intonation
        // check, the fret between its neighbours, under a FRET caption.
        const float noteY = trackY + (mCompact ? 92.0f : 40.0f + 30.0f + 40.0f);

        if (!r.detected)
        {
            DrawText(cnv, Tr("tuner.playAString"), Font(Weight::Regular).size(24.0f), mTheme.ModalTextMuted(),
                     {(b.left + b.right) * 0.5f, noteY}, canvas::center | canvas::middle);
            return;
        }

        const auto side = Font(Weight::Regular).size(24.0f);
        DrawText(cnv, r.noteLeft, side, mTheme.ModalTextMuted(), {b.left + 30.0f, noteY + 10.0f},
                 canvas::left | canvas::middle);
        DrawText(cnv, r.noteRight, side, mTheme.ModalTextMuted(), {b.right - 30.0f, noteY + 10.0f},
                 canvas::right | canvas::middle);

        if (mFretMode)
        {
            DrawText(cnv, Tr("app.fret"), Font(Weight::SemiBold).size(11.0f), mTheme.ModalTextMuted(),
                     {(b.left + b.right) * 0.5f, noteY - 42.0f}, canvas::center | canvas::middle);
        }

        DrawText(cnv, r.note, Font(Weight::Regular).size(72.0f), mTheme.ModalText(), {(b.left + b.right) * 0.5f, noteY},
                 canvas::center | canvas::middle);
    }

    /// The reading, and the fret it is nearest while the intonation check has a string set
    /// (tuner.ts's intonationReadout): the fret takes the note's place and its cents the needle.
    void Set(const guitarfx::uiclient::TunerModel::Reading& reading,
             const std::optional<guitarfx::uiclient::intonation::FretReading>& fret = std::nullopt)
    {
        mReading = reading;
        mFretMode = fret.has_value();

        if (fret && reading.detected)
        {
            using guitarfx::uiclient::TunerModel;
            mReading.note = std::to_string(fret->fret);
            mReading.noteLeft = fret->fret > 0 ? std::to_string(fret->fret - 1) : std::string();
            mReading.noteRight =
                fret->fret < guitarfx::uiclient::intonation::kMaxFret ? std::to_string(fret->fret + 1) : std::string();
            mReading.cents = fret->cents;
            mReading.inTune = std::abs(fret->cents) < TunerModel::kInTuneCents;
            mReading.needle = std::clamp(0.5 + (fret->cents / 50.0) * 0.45, 0.05, 0.95);
        }

        SayChange();
    }

    /// The reading as words: the note (or fret) and how far off it is.
    [[nodiscard]] std::string Spoken() const
    {
        const auto& r = mReading;

        if (!r.detected)
        {
            return Tr("app.noNote");
        }

        std::string note = mFretMode ? Tr("common.fret", {{"fretFrom", r.note}}) : r.note;

        // "C#" read as "C sharp", not "C number".
        if (const auto hash = note.find('#'); hash != std::string::npos)
        {
            note.replace(hash, 1, std::string(" ") + Tr("tuner.sharp"));
        }

        if (r.inTune)
        {
            return Tr("app.inTune", {{"note", note}});
        }

        const int cents = static_cast<int>(std::lround(std::abs(r.cents)));
        return Tr(
            "app.cents",
            {{"note", note}, {"count", cents}, {"cents", (r.cents < 0.0 ? Tr("tuner.flat") : Tr("tuner.sharp"))}});
    }

    [[nodiscard]] std::optional<AccessInfo> DescribeStatic() const override
    {
        AccessInfo info;
        info.role = AccessRole::Label;
        info.name = Tr("app.tuner", {{"spoken", Spoken()}});
        return info;
    }

  private:
    /// Tells a screen reader when the note, or which side of in tune it is, changes: at most
    /// once a second, and only once a reading has held for a quarter of one, so a string
    /// settling is not read out at every step.
    void SayChange()
    {
        const auto& r = mReading;
        const std::string state = !r.detected ? std::string() : r.note + (r.inTune ? "=" : r.cents < 0.0 ? "<" : ">");
        const double now = UiSession::Now();

        if (state != mHeldState)
        {
            mHeldState = state;
            mHeldSince = now;
            return;
        }

        if (state.empty() || state == mSaidState || now - mHeldSince < 0.25 || now - mSaidAt < 1.0)
        {
            return;
        }

        mSaidState = state;
        mSaidAt = now;
        AccessBridge::Announce(Spoken());
    }

    std::string mHeldState, mSaidState;
    double mHeldSince = 0.0, mSaidAt = -10.0;
    float mShown = 0.5f; // where the puck is drawn, sliding to the reading
    double mShownAt = 0.0;
    const Theme& mTheme;
    bool mCompact = false;
    guitarfx::uiclient::TunerModel::Reading mReading;
    bool mFretMode = false;
};

/// What the tuner is made of, for its dialog and its page to lay out.
struct Shell::TunerParts
{
    std::shared_ptr<TunerFace> face;
    Ptr units, reference, intonation, mute;
    std::shared_ptr<IntonationPanel> panel, strings;
    std::vector<Ptr> buttons;
    std::function<void()> sync; ///< puts the engine's last reading in them
};

Shell::TunerParts Shell::MakeTuner(bool compactFace)
{
    auto& commands = mSession.Commands();
    auto face = std::make_shared<TunerFace>(mTheme, compactFace);
    auto model = std::make_shared<guitarfx::uiclient::TunerModel>();
    const auto setReference = [&commands](double hz) {
        commands.SetTunerReference(std::clamp(std::round(hz * 10.0) / 10.0, 400.0, 480.0));
    };

    // The header's Mute: the output is silent while tuning unless the tuner is live.
    auto mute = std::make_shared<IconButton>(mTheme, mIcons, "ui-speaker", IconButton::Look::Ghost);
    mute->Size(28, 28).IconSize(18).Label(Tr("common.mute"), 13.0f).LabelPadding(16.0f);
    mute->onClick = [this, &commands] { commands.SetTunerLiveMode(!mState.tuner.liveMode); };

    // ── The controls: the reading's unit and the reference pitch ──
    auto units = std::make_shared<Segmented>(mTheme, std::vector<std::string>{Tr("common.cents"), "Hz"});
    units->Select(gTunerShowsHz ? 1 : 0);
    units->AccessName(Tr("app.reading2"));
    auto reference = std::make_shared<Stepper>(mTheme, 148.0f);
    reference->onStep = [this, setReference](int direction, bool) {
        setReference(mState.tuner.referenceFrequency + 0.1 * direction);
    };
    reference->AccessName(Tr("app.referencePitchHz"));
    // A pitch typed in where it shows.
    reference->editText = [this] { return Fixed(mState.tuner.referenceFrequency, 1); };
    reference->onTyped = [setReference](const std::string& text) {
        char* end = nullptr;
        const double hz = std::strtod(text.c_str(), &end);

        if (end != text.c_str() && hz >= 400.0 && hz <= 480.0)
        {
            setReference(hz);
        }
    };

    // ── The intonation check: its switch in the header, and its panel and buttons under the face ──
    auto& intonation = Intonation();
    intonation.ResetReadings();
    auto intonationBtn = std::make_shared<Button>(mTheme, Tr("common.intonation"), nullptr, Button::Style::Plain);
    intonationBtn->Selected(gTunerIntonation);
    intonationBtn->OnClick([this] {
        gTunerIntonation = !gTunerIntonation;

        if (mPage == Page::Tuner)
        {
            Mark(kPage);
            return;
        }

        // The dialog changes height: it opens again, after this click is done with its button.
        mSession.PostToUi([this, alive = std::weak_ptr<bool>(mAlive)] {
            if (alive.expired() || !mTunerOpen)
            {
                return;
            }

            mTunerReopening = true;
            OpenTuner();
        });
    });
    auto panel = std::make_shared<IntonationPanel>(mTheme, IntonationPanel::Part::Status);
    auto strings = std::make_shared<IntonationPanel>(mTheme, IntonationPanel::Part::Strings);
    auto setOpen = std::make_shared<Button>(mTheme, Tr("tuner.setOpenString"), nullptr, Button::Style::Primary);
    auto newString = std::make_shared<Button>(mTheme, Tr("common.newString"));
    auto clear = std::make_shared<Button>(mTheme, Tr("common.clearResults"));
    // The last reading handed to the check: the feed may notify more than once per reading.
    auto lastReading = std::make_shared<std::uint64_t>(mState.tuner.readings);

    auto sync = [this, weakFace = std::weak_ptr(face), model, weakMute = std::weak_ptr(mute),
                 weakRef = std::weak_ptr(reference), weakUnits = std::weak_ptr(units), weakPanel = std::weak_ptr(panel),
                 weakStrings = std::weak_ptr(strings), weakSetOpen = std::weak_ptr(setOpen),
                 weakNewString = std::weak_ptr(newString), weakClear = std::weak_ptr(clear), lastReading] {
        const auto face = weakFace.lock();
        const auto mute = weakMute.lock();
        const auto reference = weakRef.lock();
        const auto units = weakUnits.lock();

        if (!face || !mute || !reference || !units)
        {
            return;
        }

        const auto& t = mState.tuner;
        auto& check = Intonation();
        check.SetReferenceFrequency(t.referenceFrequency);

        if (t.readings != *lastReading)
        {
            *lastReading = t.readings;
            check.Push({t.detected, t.frequency, t.levelDb});
        }

        const auto reading = model->Push(t.detected, t.noteName, t.octave, t.centOffset, t.frequency);
        face->Set(reading, gTunerIntonation && reading.detected ? check.Readout(reading.frequency) : std::nullopt);

        if (gTunerIntonation)
        {
            const auto panel = weakPanel.lock();
            const auto strings = weakStrings.lock();
            const auto setOpen = weakSetOpen.lock();
            const auto newString = weakNewString.lock();
            const auto clear = weakClear.lock();

            if (panel && strings && setOpen && newString && clear)
            {
                const auto view = check.GetView();
                setOpen->Enabled(!view.hasString && view.candidate.has_value());
                newString->Enabled(view.hasString);
                clear->Enabled(!view.strings.empty());
                panel->Set(view);
                strings->Set(view);

                for (el::element* e : std::initializer_list<el::element*>{panel.get(), strings.get(), setOpen.get(),
                                                                          newString.get(), clear.get()})
                {
                    mSession.Repaint(*e);
                }
            }
        }

        // As the web UI's .tuner-mute-btn: muted, it takes the accent.
        mute->Ink(t.liveMode ? mTheme.ModalTextMuted() : mTheme.Accent());
        mute->Tooltip(t.liveMode ? Tr("tuner.muteOutputWhileTuning") : Tr("common.unmuteOutput"));
        mute->AccessName(t.liveMode ? Tr("tuner.muteOutputWhileTuning") : Tr("common.unmuteOutput"));
        reference->Set(Tr("tuner.a4", {{"hz", Fixed(t.referenceFrequency, 1)}}));
        units->Select(gTunerShowsHz ? 1 : 0);

        for (el::element* e : std::initializer_list<el::element*>{face.get(), mute.get(), reference.get(), units.get()})
        {
            mSession.Repaint(*e);
        }
    };
    units->onSelect = [sync](int index) {
        gTunerShowsHz = index == 1;
        sync();
    };
    setOpen->OnClick([sync] {
        Intonation().SetOpenString();
        sync();
    });
    newString->OnClick([sync] {
        Intonation().NewString();
        sync();
    });
    clear->OnClick([sync] {
        Intonation().Clear();
        sync();
    });

    return {face, units, reference, intonationBtn, mute, panel, strings, {setOpen, newString, clear}, sync};
}

namespace
{
constexpr float kButtonsHeight = 48.0f;

/// The intonation check, in the web UI's order: the step, the measurement and advice, the
/// buttons, then the strings.
Ptr IntonationCheck(const std::shared_ptr<IntonationPanel>& panel, const std::shared_ptr<IntonationPanel>& strings,
                    const std::vector<Ptr>& buttons)
{
    std::vector<Ptr> row;

    for (const auto& button : buttons)
    {
        row.insert(row.end(), {Middle(button), HGap(8)});
    }

    row.push_back(Stretch());
    return Col({panel, FixedHeight(kButtonsHeight, Pad(20, 0, 12, 8, Middle(Row(row)))), strings});
}
} // namespace

Ptr Shell::BuildTunerPage()
{
    // One line over the reading: the title, the units and the reference, then the dialog's own
    // buttons. Upright, the units take a line of their own.
    constexpr float kFaceWidth = 640.0f;
    constexpr float kCheckWidth = 370.0f;
    const float room = StageHeight() - PageBarHeight(true);
    // On its side a phone has the width for the check beside the reading, not the height for it below.
    const bool beside = gTunerIntonation && StageWidth() >= 2.0f * 300.0f && room < 520.0f;
    const auto parts = MakeTuner((gTunerIntonation && !beside) || room < TunerFace::kHeight);
    mTunerSubs.clear();
    mTunerSubs.push_back(mSession.Client().Subscribe(Topic::Tuner, parts.sync));

    auto title = std::make_shared<Text>(mTheme, Tr("common.tuner"), 14.0f, Weight::Title);
    title->Colour(mTheme.Text()).Fixed(true);
    auto close = BarIcon("ui-close", Tr("common.close"));
    close->onClick = [this] { CloseTuner(); };
    std::vector<Ptr> units{parts.units, parts.reference};

    if (!PhoneUpright())
    {
        units.insert(units.begin(), Stretch());
        units.push_back(Stretch());
    }

    auto bar = BuildPageBar({{title}, std::move(units), {parts.intonation, parts.mute, close}});
    // A reading taller than the room is drawn smaller, never scrolled.
    const float faceZoom = std::min(1.0f, room / parts.face->Height());
    const float faceHeight = parts.face->Height() * faceZoom;
    const float roomAcross = StageWidth() - (beside ? kCheckWidth : 0.0f);
    Ptr reading = FixedHeight(faceHeight, Zoomed(parts.face, faceZoom));

    if (roomAcross > kFaceWidth)
    {
        reading = Row({Stretch(), FixedWidth(kFaceWidth, reading), Stretch()});
    }

    Ptr body;

    if (beside)
    {
        body = Row({Middle(reading),
                    FixedWidth(kCheckWidth, VScroll(IntonationCheck(parts.panel, parts.strings, parts.buttons)))});
    }
    else if (gTunerIntonation)
    {
        body = VScroll(Col({reading, IntonationCheck(parts.panel, parts.strings, parts.buttons)}));
    }
    else
    {
        body = Middle(reading);
    }

    parts.sync();
    return Over(Col({bar, Yielding(body)}), std::make_shared<StageBackdrop>(mTheme));
}

void Shell::ToggleTuner()
{
    if (mTunerOpen)
    {
        CloseTuner();
    }
    else
    {
        OpenTuner();
    }
}

void Shell::CloseTuner()
{
    if (mPage == Page::Tuner)
    {
        SwitchPage(mPageBeforeTuner);
    }
    else if (mTunerOpen)
    {
        CloseOverlayLayer(mTunerLayer);
    }
}

void Shell::StopTuner()
{
    mTunerSubs.clear();
    mTunerOpen = false;

    if (mState.tuner.active)
    {
        mSession.Commands().SetTunerActive(false);
    }
}

void Shell::OpenTuner(bool sendStart)
{
    // The tuner listens only while it is open.
    const auto listen = [this, sendStart] {
        mTunerOpen = true;

        if (sendStart && !mState.tuner.active)
        {
            mSession.Commands().SetTunerActive(true);
        }
    };

    // In a small window a dialog covers nearly all of the page under it: the tuner is a page there. Its
    // dialog is for a footswitch that opens it while another dialog is open as a page.
    if (!mWide && (mPage == Page::Tuner || !PageCovered()))
    {
        SwitchPage(Page::Tuner);
        listen();
        return;
    }

    const auto parts = MakeTuner(gTunerIntonation);
    const auto& face = parts.face;
    const auto& panel = parts.panel;
    const auto& strings = parts.strings;
    const Ptr body = gTunerIntonation ? Col({face, IntonationCheck(panel, strings, parts.buttons)}) : Ptr(face);

    ShowDialog({.title = Tr("common.tuner"),
                .body = body,
                .footerLeft = Row({Middle(parts.units), Stretch(), Middle(parts.reference)}),
                .headerExtras = {parts.intonation, parts.mute},
                .width = 560.0f,
                .height = kDialogHeaderHeight + face->Height() + kDialogFooterHeight + 14.0f +
                          (gTunerIntonation ? panel->Height() + kButtonsHeight + strings->Height() : 0.0f),
                .padX = 0.0f,
                .padY = 0.0f});

    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Tuner, parts.sync));
    mTunerLayer = mOverlay;
    // ShowDialog closed the dialog it replaces first, so a reopening is over by here.
    mTunerReopening = false;
    mOnOverlayClosed = [this] {
        if (!mTunerReopening)
        {
            StopTuner();
        }
    };
    listen();
    parts.sync();
}
} // namespace nanoq::ui
