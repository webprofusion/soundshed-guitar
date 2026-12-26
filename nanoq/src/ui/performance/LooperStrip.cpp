// The looper, as the web UI's looper strip has it (looper.ts, looper/strip.ts, looper/layers.ts):
// docked over the footer while it is open, with the state button (Rec, Play, Dub), Stop, Undo,
// Redo and Clear, the loop's waveform, playhead and progress (and the count-in over them), the
// loop's name and Save, its modes, and Layers (a panel under the row), Loops and Options (menus
// that drop from their buttons and leave the strip live under them).
// What a narrow strip has no room for is in Options (OpenLooperOptions).
// The engine records and plays (LooperService*.cpp); this shows what it reports
// (uiclient/Looper.h, Topic::Looper) and sends its commands. The Loop button in the footer shows
// only while the Looper feature is on and the app is the standalone one.

#include "ui/Drawn.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/shell/FrameParts.h"
#include "ui/performance/Waveform.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/Looper.h"
#include "uiclient/UiShared.generated.h"

#include <algorithm>
#include <cmath>
#include <cstdio>

namespace nanoq::ui
{
namespace shared = guitarfx::uiclient::shared;

using frame::ToolButton;
using guitarfx::uiclient::Topic;

/// Over the strip's display: the loop's progress along its foot (.looper-progress, 3 px) and,
/// while it counts in, the beats left as a big number over a veil (.looper-countin).
class LooperDisplayFace final : public el::element, public Drawn
{
  public:
    explicit LooperDisplayFace(const Theme& theme) : mTheme(theme)
    {
    }

    void Set(float progress, int countIn)
    {
        mProgress = std::clamp(progress, 0.0f, 1.0f);
        mCountIn = countIn;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{0.0f, 0.0f}, {el::full_extent, el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const el::rect bar{b.left, b.bottom - 3.0f, b.right, b.bottom};
        cnv.fill_style(mTheme.Input());
        cnv.fill_round_rect(bar, 1.5f);

        if (mProgress > 0.0f)
        {
            auto fill = bar;
            fill.right = bar.left + std::max(3.0f, bar.width() * mProgress);
            cnv.fill_style(mTheme.Text());
            cnv.fill_round_rect(fill, 1.5f);
        }

        if (mCountIn > 0)
        {
            cnv.fill_style(mTheme.Bar().opacity(0.7f));
            cnv.fill_rect(b);
            FillText(cnv, std::to_string(mCountIn), Font(Weight::Title).size(34.0f), kDub, b, HAlign::Centre);
        }
    }

    /// The web's --looper-rec, --looper-dub and --looper-play.
    static constexpr el::color kRec = el::rgba(217, 68, 76, 255);
    static constexpr el::color kDub = el::rgba(224, 161, 42, 255);
    static constexpr el::color kPlay = el::rgba(63, 168, 100, 255);

  private:
    const Theme& mTheme;
    float mProgress = 0.0f;
    int mCountIn = 0;
};

namespace
{
/// A layer's swatch: the hue at the web UI's saturation and lightness.
el::color HueColour(float hue)
{
    const float s = 0.55f, l = 0.58f;
    const float c = (1.0f - std::abs(2.0f * l - 1.0f)) * s;
    const float h = std::fmod(hue, 360.0f) / 60.0f;
    const float x = c * (1.0f - std::abs(std::fmod(h, 2.0f) - 1.0f));
    float r = 0, g = 0, b = 0;

    if (h < 1)
    {
        r = c, g = x;
    }
    else if (h < 2)
    {
        r = x, g = c;
    }
    else if (h < 3)
    {
        g = c, b = x;
    }
    else if (h < 4)
    {
        g = x, b = c;
    }
    else if (h < 5)
    {
        r = x, b = c;
    }
    else
    {
        r = c, b = x;
    }

    const float m = l - c * 0.5f;
    return el::color{r + m, g + m, b + m, 1.0f};
}

/// Its subject with no minimum width (Layout.h's Yielding drops the minimum height too, which
/// would let the frame's column squash the strip).
template <el::concepts::Element Subject> class WidthYielding : public el::proxy<Subject>
{
  public:
    explicit WidthYielding(Subject subject) : el::proxy<Subject>(std::move(subject))
    {
    }

    el::view_limits limits(const el::basic_context& ctx) const override
    {
        auto l = this->subject().limits(ctx);
        l.min.x = 0.0f;
        return l;
    }
};

std::string Seconds(double seconds)
{
    char text[24];
    std::snprintf(text, sizeof(text), "%.1f s", seconds);
    return text;
}

/// The tempo the loop plays at, or the metronome's before there is one.
std::string TempoText(const guitarfx::uiclient::ClientState& state)
{
    const double bpm = state.looper.tempoBpm > 0.0 ? state.looper.tempoBpm : state.metronome.bpm;
    return Tr("common.bpm", {{"tempo", static_cast<int>(std::lround(bpm))}});
}

std::string Trimmed(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t");

    if (first == std::string::npos)
    {
        return {};
    }

    return text.substr(first, text.find_last_not_of(" \t") - first + 1);
}

/// One line per layer where the panel has the width for it (as the web's row), else two: its
/// name and buttons over its Level and Balance.
constexpr float kOneLineLayers = 1000.0f;
constexpr float kLayerLine = 60.0f;  // a one-line layer, with its rule
constexpr float kLayerLines = 95.0f; // a two-line layer
constexpr float kDrumsLine = 57.0f;  // the drums, one line at any width, with their rule

/// The metronome's own range (MetronomeService).
constexpr double kDrumsMinDb = -60.0;
constexpr double kDrumsMaxDb = 12.0;
constexpr double kDrumsDefaultDb = -12.0;

std::string BalanceText(double balance)
{
    const int pct = static_cast<int>(std::lround(balance * 100.0));

    if (std::abs(pct) <= 1)
    {
        return "C";
    }

    return (pct < 0 ? "L" : "R") + std::to_string(std::abs(pct));
}

std::string DrumsLevelText(double db)
{
    return std::to_string(static_cast<int>(std::lround(db))) + " dB";
}
} // namespace

float Shell::LooperLayersHeight() const
{
    const auto count = static_cast<float>(mState.looper.layers.size());
    const float rows =
        count == 0.0f ? 40.0f : 39.0f + count * (StageWidth() >= kOneLineLayers ? kLayerLine : kLayerLines);
    // As the web's max-height: 40vh, the rest scrolled.
    return std::min(std::floor(ViewSize().y * 0.4f), kDrumsLine + rows + 10.0f);
}

bool Shell::LooperShown() const
{
    return guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::Recording) &&
           mState.looper.available;
}

void Shell::ToggleLooper()
{
    mLooperOpen = !mLooperOpen && LooperShown();
    mLooperShape.clear();

    if (mLooperOpen)
    {
        mSession.Commands().GetLooperProjects();

        if (!mState.riffs.known)
        {
            mSession.Commands().GetRiffLibrary();
        }
    }

    SyncLooper();
    // The strip takes its height from the stage: the chain and the editor are sized for what is
    // left (StageHeight, in their signatures). The compact rail's Looper button lights with it.
    Mark(kTransport | kChain | kPage | kRail);
}

std::string Shell::LooperShape() const
{
    // What changes the strip's controls, as opposed to what moves while it plays.
    // Note: l.dirty is updated in place via mLooperDirtyDot so dragging a layer slider on a clean
    // saved loop does not rebuild the strip and abort the drag.
    const auto& l = mState.looper;
    const auto& s = l.settings;
    return std::string(mWide ? "w" : "c") + std::to_string(static_cast<int>(StageWidth() / 40.0f)) + "|" + l.state +
           "|" + (l.canUndo ? "u" : "") + (l.canRedo ? "r" : "") + (l.click ? "c" : "") + (l.tempoLocked ? "t" : "") +
           (l.recoverable ? "R" : "") + "|" + std::to_string(l.layerCount) + "|" + s.start + s.length +
           std::to_string(s.bars) + "|" + std::to_string(static_cast<int>(l.tempoBpm)) + "|" +
           std::to_string(static_cast<int>(mState.metronome.bpm)) + "|" + l.projectTitle +
           (mLooperLayersOpen ? "|L" + std::to_string(static_cast<int>(LooperLayersHeight())) : std::string());
}

Ptr Shell::BuildLooperStrip()
{
    auto& commands = mSession.Commands();
    const auto& l = mState.looper;
    const auto& s = l.settings;
    const bool empty = l.state == "empty";

    mLooperMain = std::make_shared<Button>(
        mTheme, guitarfx::uiclient::LooperMainButtonLabel(l.state),
        [this] { mSession.Commands().LooperCommand("recPlayDub"); }, Button::Style::Primary);
    mLooperMain->MinWidth(76).Tooltip(Tr("looper.recordPlayOverdub"));
    auto stop =
        ToolButton(mTheme, mIcons, "ui-stop", [this] { mSession.Commands().LooperCommand("stop"); }, 28.0f, 13.0f);
    stop->Disabled(empty);
    stop->Tooltip(Tr("common.stop"));
    stop->AccessName(Tr("common.stop"));
    // Undo also cancels a take in progress.
    auto undo =
        ToolButton(mTheme, mIcons, "ui-undo", [this] { mSession.Commands().LooperCommand("undo"); }, 28.0f, 15.0f);
    undo->Disabled(!l.canUndo && !guitarfx::uiclient::LooperTaking(l.state));
    undo->Tooltip(Tr("common.undo"));
    undo->AccessName(Tr("common.undo"));
    auto redo =
        ToolButton(mTheme, mIcons, "ui-redo", [this] { mSession.Commands().LooperCommand("redo"); }, 28.0f, 15.0f);
    redo->Disabled(!l.canRedo);
    redo->Tooltip(Tr("common.redo"));
    redo->AccessName(Tr("common.redo"));
    auto clear = ToolButton(mTheme, mIcons, "ui-trash", [this] { ClearLooperWithConfirm(); }, 28.0f, 14.0f);
    clear->Disabled(empty && !l.canRedo);
    clear->Tooltip(Tr("looper.clearTheLoop"));
    clear->AccessName(Tr("looper.clearTheLoop"));

    mLooperWave = std::make_shared<Waveform>(mTheme, 13.0f);
    mLooperWave->Colour(mTheme.Pick(el::rgba(122, 162, 200, 255), el::rgba(48, 98, 152, 255)));
    mLooperStatus = std::make_shared<Text>(mTheme, "", 11.0f, Weight::SemiBold);
    mLooperTime = std::make_shared<Text>(mTheme, "", 11.0f);
    mLooperTime->Colour(mTheme.TextSecondary());
    mLooperBar = std::make_shared<Text>(mTheme, "", 11.0f);
    mLooperBar->Colour(mTheme.TextSecondary()).Alignment(HAlign::Right);
    mLooperFace = std::make_shared<LooperDisplayFace>(mTheme);
    // Narrower columns on the smallest strip, so the layer count after them is not cut short.
    const bool narrow = !mWide && StageWidth() < 680.0f;
    // The readout, the waveform, and the progress bar the face draws along the foot (13+1+13+3 = 30 px).
    Ptr display = el::share(
        el::layer(el::hold(mLooperFace),
                  el::hold(Col({FixedHeight(13, Row({FixedWidth(narrow ? 96.0f : 112.0f, mLooperStatus),
                                                     FixedWidth(narrow ? 90.0f : 100.0f, mLooperTime), mLooperBar})),
                                VGap(1), mLooperWave, VGap(3)}))));

    const auto segment = [this](const char* text, bool on, std::function<void()> onClick) {
        auto b = std::make_shared<Button>(mTheme, text, std::move(onClick), Button::Style::Plain);
        b->MinWidth(48).TextSize(10.5f).Selected(on);
        return b;
    };
    const auto tool = [this](const std::string& text, std::function<void()> onClick) {
        auto b = std::make_shared<Button>(mTheme, text, std::move(onClick), Button::Style::Plain);
        b->MinWidth(58).TextSize(10.5f);
        return b;
    };

    const std::string layersLabel =
        l.layerCount > 0 ? Tr("looper.layers", {{"layerCount", l.layerCount}}) : Tr("common.layers");
    auto layers = tool(layersLabel, [this] { ToggleLooperLayers(); });
    layers->Selected(mLooperLayersOpen);
    layers->AccessName(mLooperLayersOpen ? Tr("looper.hideTheLoopsLayers") : Tr("looper.showTheLoopsLayers"));
    auto loops = tool(Tr("common.loops"), [this] { OpenLooperLoops(); });
    loops->Dot(l.recoverable).On(l.recoverable);
    loops->Tooltip(l.recoverable ? Tr("looper.savedLoopsUnsavedSessionCan") : Tr("looper.savedLoops"));
    auto exports = tool(Tr("common.export"), [this] { OpenLooperExport(); });
    exports->Tooltip(Tr("looper.exportTheLoop"));
    auto options = tool(Tr("common.options"), [this] { OpenLooperOptions(); });
    options->Tooltip(Tr("looper.looperOptions"));
    // Where the menus hang from.
    auto loopsAt = std::make_shared<BoundsProbe>(loops, [this](el::rect r) { mLooperLoopsRect = r; });
    auto exportAt = std::make_shared<BoundsProbe>(exports, [this](el::rect r) { mLooperExportRect = r; });
    auto optionsAt = std::make_shared<BoundsProbe>(options, [this](el::rect r) { mLooperOptionsRect = r; });

    // What fits: the strip must never hold the window wider than it is. Options is always on
    // it, and what a narrow strip leaves out is in Options: the modes and Click, and in the
    // compact layout the loop's name and Save, Export, and Redo and Clear where they do not fit beside
    // Undo (the compact strip with them is about 620 px; the stage is 580 at the smallest
    // window). Each width threshold is a multiple of 40, as LooperShape rebuilds the strip in
    // 40 px steps.
    const float width = StageWidth();
    std::vector<Ptr> row{HGap(10), mLooperMain, HGap(6), stop, HGap(2), undo};
    std::vector<std::shared_ptr<Button>> faced{loops, exports, options};
    // Touch sizes: the buttons are hit over 40 px (the icons 44 wide), drawn as before; Redo and
    // Clear then need 80 px more.
    const bool touch = metrics::Touch();

    if (mWide || width >= (touch ? 760.0f : 680.0f))
    {
        row.insert(row.end(), {HGap(2), redo, HGap(2), clear});
    }

    row.insert(row.end(), {HGap(narrow ? 8.0f : 12.0f), display, HGap(narrow ? 8.0f : 12.0f)});

    // The loop's project, as the web's: its name, the unsaved mark, Save and the saved loops.
    if (mWide)
    {
        if (!mLooperTitleBox)
        {
            auto [element, box] = el::input_box(Tr("common.untitledLoop"), Font(Weight::Regular).size(11.0f), 1.0f);
            mLooperTitleBox = box;
            mLooperTitleField = el::share(std::move(element));
            box->on_enter = [this](std::string_view) {
                if (mState.looper.layerCount > 0 && mLooperTitleBox)
                {
                    mSession.Commands().SaveLooperProject(Trimmed(mLooperTitleBox->get_utf8()));
                }

                return true;
            };
        }

        // The engine's name, when it changes (a save, a load); what is being typed otherwise.
        if (l.projectTitle != mLooperTitleShown)
        {
            mLooperTitleShown = l.projectTitle;
            mLooperTitleBox->set_text(l.projectTitle);
        }

        auto save = tool(Tr("common.save"), [this] {
            mSession.Commands().SaveLooperProject(mLooperTitleBox ? Trimmed(mLooperTitleBox->get_utf8())
                                                                  : std::string());
        });
        save->Enabled(l.layerCount > 0);
        faced.push_back(save);
        mLooperDirtyDot = std::make_shared<Text>(mTheme, l.dirty ? "\xE2\x80\xA2" : "", 16.0f, Weight::SemiBold);
        mLooperDirtyDot->Colour(mTheme.Pick(LooperDisplayFace::kDub, el::rgba(176, 114, 10, 255)))
            .Alignment(HAlign::Centre);
        row.insert(row.end(),
                   {FixedWidth(130, Middle(FixedHeight(28, mLooperTitleField))), FixedWidth(14, mLooperDirtyDot)});
        row.insert(row.end(), {save, HGap(4), loopsAt, HGap(4), exportAt, HGap(12)});
    }
    else
    {
        mLooperDirtyDot.reset();
    }

    if (mWide && width >= 1160.0f)
    {
        auto click = segment(Tr("common.click"), l.click,
                             [this] { mSession.Commands().SetMetronomeEnabled(!mState.looper.click); });
        click->Dot(true).On(l.click);
        click->Tooltip(Tr("looper.theMetronomeAsTheLoops"));
        row.insert(row.end(), {click, HGap(8)});
    }

    if (mWide && width >= 1440.0f)
    {
        auto press = segment(Tr("looper.press"), s.start != "armed",
                             [this] { mSession.Commands().SetLooper({{"start", "press"}}); });
        auto armed = segment(Tr("looper.armed"), s.start == "armed",
                             [this] { mSession.Commands().SetLooper({{"start", "armed"}}); });
        auto free = segment(Tr("looper.free"), s.length != "bars",
                            [this] { mSession.Commands().SetLooper({{"length", "free"}}); });
        auto bars = segment(Tr("looper.bars2"), s.length == "bars",
                            [this] { mSession.Commands().SetLooper({{"length", "bars"}}); });
        row.insert(row.end(), {press, armed, HGap(8), free, bars});

        if (s.length == "bars")
        {
            const int n = s.bars;
            auto fewer =
                segment("-", false, [this, n] { mSession.Commands().SetLooper({{"bars", std::max(1, n - 1)}}); });
            auto more = segment("+", false, [this, n] {
                mSession.Commands().SetLooper({{"bars", std::min(shared::kLooperMaxBars, n + 1)}});
            });
            fewer->MinWidth(26);
            more->MinWidth(26);
            fewer->AccessName(Tr("looper.fewerBars"));
            more->AccessName(Tr("looper.moreBars"));
            auto count = std::make_shared<Text>(mTheme, std::to_string(n), 11.0f, Weight::SemiBold);
            count->Alignment(HAlign::Centre);
            row.insert(row.end(), {HGap(4), fewer, FixedWidth(26, count), more});
        }

        // The tempo the loop plays at; locked while a Bars loop holds it.
        auto tempo = segment(TempoText(mState).c_str(), l.tempoLocked, [this] { OpenMetronome(); });
        tempo->MinWidth(70);
        tempo->Tooltip(l.tempoLocked ? Tr("looper.tempoLockedToTheLoop") : Tr("looper.openTheMetronome"));
        row.insert(row.end(), {HGap(8), tempo, HGap(8)});
    }

    if (mWide)
    {
        row.insert(row.end(), {optionsAt, HGap(4), layers, HGap(10)});
    }
    else
    {
        row.insert(row.end(), {layers, HGap(4), loopsAt, HGap(4), optionsAt, HGap(8)});
    }

    SyncLooperLive();
    // Touch sizes: the row is the strip's height less 3 px each side, and the buttons are drawn
    // as tall as before in the middle of it.
    const float padY = touch ? 3.0f : 8.0f;

    if (touch)
    {
        const float face = LooperRowHeight() - 16.0f;

        for (auto& e : row)
        {
            if (auto b = std::dynamic_pointer_cast<Button>(e))
            {
                b->FaceHeight(face);
            }
        }

        for (auto& b : faced)
        {
            b->FaceHeight(face);
        }

        std::replace(row.begin(), row.end(), display, Middle(FixedHeight(face, display)));
    }

    Ptr strip = FixedHeight(LooperRowHeight(), Fill(mTheme.Bar(), PadXY(0, padY, Row(row))));

    if (mLooperLayersOpen)
    {
        strip = Col({strip, FixedHeight(LooperLayersHeight(), Fill(mTheme.Bar(), PadXY(12, 0, BuildLooperLayers())))});
    }
    else
    {
        mLooperLayerSubs.clear();
    }

    // Where a tap leaves its menus open (ShowLooperMenu).
    strip = std::make_shared<BoundsProbe>(strip, [this](el::rect r) { mLooperStripRect = r; });

    // No minimum width: a strip built for a wider window must not hold the window at that width
    // while the window shrinks; it is rebuilt for the new width at the next tick (LooperShape).
    return el::share(WidthYielding(el::hold_any(strip)));
}

void Shell::ToggleLooperLayers()
{
    // Close any open Loops/Options popover so expanding the strip upward doesn't detach it.
    if (mLooperMenu != 0)
    {
        CloseLooperMenu(mLooperMenu);
    }

    // After the press: the strip it is on is rebuilt.
    mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive)] {
        if (!alive.lock())
        {
            return;
        }

        mLooperLayersOpen = !mLooperLayersOpen;
        SyncLooper();
    });
}

void Shell::SyncLooperLive()
{
    if (!mLooperWave)
    {
        return;
    }

    const auto& l = mState.looper;
    const double now = guitarfx::uiclient::LooperClockNow();
    const double position = guitarfx::uiclient::LooperPositionNow(l, now);

    mLooperMain->Set(guitarfx::uiclient::LooperMainButtonLabel(l.state));

    if (l.state == "recording" || l.state == "overdubbing" || l.state == "stopped")
    {
        mLooperMain->FillColour(LooperDisplayFace::kPlay);
    }
    else if (l.state == "playing" || l.state == "overdubArmed")
    {
        mLooperMain->FillColour(LooperDisplayFace::kDub);
    }
    else
    {
        mLooperMain->FillColour(LooperDisplayFace::kRec);
    }

    mLooperStatus->Set(guitarfx::uiclient::LooperStatusText(l));
    mLooperFace->Set(l.lengthSec > 0.0 ? static_cast<float>(position / l.lengthSec) : 0.0f,
                     l.state == "countIn" ? l.countInBeatsLeft : 0);

    if (l.state == "recording" || l.state == "overdubbing")
    {
        mLooperStatus->Colour(mTheme.Error());
    }
    else if (l.state == "armed" || l.state == "overdubArmed")
    {
        const float pulse = 0.65f + 0.35f * static_cast<float>(std::sin(now * 6.2831853));
        mLooperStatus->Colour(mTheme.Pick(LooperDisplayFace::kDub, el::rgba(176, 114, 10, 255)).opacity(pulse));
    }
    else
    {
        mLooperStatus->Colour(mTheme.Text());
    }

    if ((l.state == "armed" || l.state == "overdubArmed") && l.armWaitingSec >= 0.0)
    {
        mLooperTime->Set(Tr("looper.waiting", {{"time", Seconds(l.armWaitingSec)}}));
    }
    else
    {
        mLooperTime->Set(guitarfx::uiclient::LooperTimeText(l, position));
    }

    mLooperBar->Set(guitarfx::uiclient::LooperBarText(l));

    if (mLooperDirtyDot)
    {
        mLooperDirtyDot->Set(l.dirty ? "\xE2\x80\xA2" : "");
    }

    mLooperWave->Peaks(guitarfx::uiclient::LooperMixPeaks(l));
    mLooperWave->Overlay(l.livePeaks);
    std::vector<float> lines;

    if (l.bars > 0)
    {
        const double offset = l.clickBar > 0.0 && l.clickBar < 1.0 ? l.clickBar : 0.0;

        for (int bar = 1; bar <= l.bars; ++bar)
        {
            const double at = (bar - offset) / l.bars;

            if (at > 0.0 && at < 1.0)
            {
                lines.push_back(static_cast<float>(at));
            }
        }
    }

    mLooperWave->BarLines(std::move(lines));
    mLooperWave->Playhead(l.lengthSec > 0.0 ? static_cast<float>(position / l.lengthSec) : -1.0f);
    mLooperWave->Empty(l.state == "empty" ? Tr("looper.pressRecAndPlay") : "");
}

void Shell::SyncLooper()
{
    // The footer's Loop button comes and goes with the feature and the standalone app.
    const bool shown = LooperShown();

    if (shown != mLooperButtonShown)
    {
        mLooperButtonShown = shown;

        if (!shown)
        {
            mLooperOpen = false;
        }

        Mark(kTransport | kChain | kPage | kRail);
    }

    if (!mLooperOpen)
    {
        if (mLooperWave)
        {
            mLooperWave.reset();
            mLooperMain.reset();
            mLooperStatus.reset();
            mLooperTime.reset();
            mLooperBar.reset();
            mLooperDirtyDot.reset();
            mLooperFace.reset();
            mLooperLayerSubs.clear();
            CloseLooperMenu(mLooperMenu);
            Fill(*mLooperSlot, FixedHeight(0, std::make_shared<el::element>()));
            mLooperShape.clear();
            mSession.View().layout();
            mSession.View().refresh();
        }

        return;
    }

    if (const auto shape = LooperShape(); shape != mLooperShape)
    {
        // Rebuilt at the height it had, only it is redrawn; at another (the Layers panel opened,
        // closed or grown), the stage over it is sized again.
        const bool wasOpen = static_cast<bool>(mLooperWave);
        const float height = LooperStripHeight();
        const bool resized = !wasOpen || height != mLooperBuiltHeight;
        mLooperShape = shape;
        mLooperBuiltHeight = height;
        Fill(*mLooperSlot, BuildLooperStrip());

        if (!resized)
        {
            mSession.View().layout(*mLooperSlot);
        }
        else
        {
            if (wasOpen)
            {
                Mark(kTransport | kChain | kPage | kRail);
            }

            mSession.View().layout();
            mSession.View().refresh();
        }

        return;
    }

    SyncLooperLive();
    RepaintLooperLive();
}

void Shell::RepaintLooperLive()
{
    for (el::element* e : std::initializer_list<el::element*>{mLooperWave.get(), mLooperTime.get(), mLooperStatus.get(),
                                                              mLooperBar.get(), mLooperDirtyDot.get(),
                                                              mLooperMain.get(), mLooperFace.get()})
    {
        if (e != nullptr)
        {
            mSession.Repaint(*e);
        }
    }
}

void Shell::TickLooper()
{
    // The engine reports the position a few times a second; between, the playhead runs on here,
    // and Armed/OverdubArmed pulses its status text.
    if (!mLooperWave)
    {
        return;
    }

    const auto& l = mState.looper;
    const bool armed = l.state == "armed" || l.state == "overdubArmed";

    if (l.playing && l.lengthSec > 0.0)
    {
        const double now = guitarfx::uiclient::LooperClockNow();
        const double position = guitarfx::uiclient::LooperPositionNow(l, now);
        mLooperFace->Set(static_cast<float>(position / l.lengthSec), 0);
        mLooperTime->Set(guitarfx::uiclient::LooperTimeText(l, position));
        mLooperWave->Playhead(static_cast<float>(position / l.lengthSec));
        mSession.Repaint(*mLooperWave);
        mSession.Repaint(*mLooperTime);
        mSession.Repaint(*mLooperFace);
    }
    else if (armed && mLooperStatus)
    {
        const double now = guitarfx::uiclient::LooperClockNow();
        const float pulse = 0.65f + 0.35f * static_cast<float>(std::sin(now * 6.2831853));
        mLooperStatus->Colour(mTheme.Pick(LooperDisplayFace::kDub, el::rgba(176, 114, 10, 255)).opacity(pulse));
        mSession.Repaint(*mLooperStatus);
    }
}

Ptr Shell::BuildLooperDrums()
{
    // The metronome, as the loop's drums (the web's looper/drums.ts): the metronome is the state.
    auto toggleSlot = MakeSlot();
    auto shown = std::make_shared<std::optional<bool>>();
    auto title = std::make_shared<Text>(mTheme, Tr("looper.drums"), 12.0f, Weight::SemiBold);
    auto kit = std::make_shared<Button>(mTheme, "", [this] { OpenMetronome(); }, Button::Style::Plain);
    kit->Flexible(true).MinWidth(80).TextSize(10.5f).Tooltip(Tr("looper.drumsSound"));

    auto level = std::make_shared<ParamSlider>(mTheme, Tr("common.level"));
    auto pan = std::make_shared<ParamSlider>(mTheme, Tr("common.pan"));
    const auto toNorm = [](double db) { return (db - kDrumsMinDb) / (kDrumsMaxDb - kDrumsMinDb); };
    level->onChange = [this, weak = std::weak_ptr<ParamSlider>(level)](double v) {
        const double db = std::round(kDrumsMinDb + v * (kDrumsMaxDb - kDrumsMinDb));

        if (auto s = weak.lock())
        {
            s->SetValueText(DrumsLevelText(db));
            mSession.Repaint(*s);
        }

        mSession.Commands().SetMetronomeVolume(db);
    };
    level->onReset = [this] { mSession.Commands().SetMetronomeVolume(kDrumsDefaultDb); };
    pan->onChange = [this, weak = std::weak_ptr<ParamSlider>(pan)](double v) {
        const double value = std::round(v * 200.0) / 100.0 - 1.0;

        if (auto s = weak.lock())
        {
            s->SetValueText(BalanceText(value));
            mSession.Repaint(*s);
        }

        mSession.Commands().SetMetronomePan(value);
    };
    pan->onReset = [this] { mSession.Commands().SetMetronomePan(0.0); };

    // Everything follows the engine, except a slider under the pointer.
    const auto sync = [this, toggleSlot, shown, kit, level, pan, toNorm] {
        const auto& m = mState.metronome;

        if (*shown != m.enabled)
        {
            const bool built = shown->has_value();
            *shown = m.enabled;
            const char* tip = Tr(m.enabled ? "looper.stopTheDrums" : "looper.startTheDrums");
            auto toggle = ToolButton(
                mTheme, mIcons, m.enabled ? "ui-stop" : "ui-play",
                [this] { mSession.Commands().SetMetronomeEnabled(!mState.metronome.enabled); }, 28.0f, 13.0f);
            toggle->Tooltip(tip);
            toggle->AccessName(tip);
            Fill(*toggleSlot, toggle);

            if (built)
            {
                mSession.View().layout(*toggleSlot);
                mSession.Repaint(*toggleSlot);
            }
        }

        std::string name = Tr("common.metronome");

        for (const auto& [id, label] : m.clickTypes)
        {
            if (id == m.clickType)
            {
                name = label;
            }
        }

        kit->Set(name);
        mSession.Repaint(*kit);

        if (!level->Dragging())
        {
            level->Update(toNorm(m.volumeDb), DrumsLevelText(m.volumeDb));
            mSession.Repaint(*level);
        }

        if (!pan->Dragging())
        {
            pan->Update((m.pan + 1.0) / 2.0, BalanceText(m.pan));
            mSession.Repaint(*pan);
        }
    };
    level->onRelease = sync;
    pan->onRelease = sync;
    mLooperLayerSubs.push_back(mSession.Client().Subscribe(Topic::Metronome, sync));
    sync();

    // In line with the layers' own Level and Balance where those are on one line.
    const bool oneLine = StageWidth() >= kOneLineLayers;
    std::vector<Ptr> row{Middle(FixedWidth(28, FixedHeight(28, toggleSlot))),
                         HGap(8),
                         FixedWidth(56, title),
                         HGap(6),
                         Middle(FixedWidth(oneLine ? 186.0f : 110.0f, FixedHeight(28, kit))),
                         HGap(oneLine ? 16.0f : 12.0f)};

    if (oneLine)
    {
        row.insert(row.end(), {FixedWidth(170, level), HGap(12), FixedWidth(170, pan), Stretch()});
    }
    else
    {
        row.insert(row.end(), {level, HGap(12), pan});
    }

    return FixedHeight(52, Pad(0, 0, 14, 0, Row(row)));
}

Ptr Shell::BuildLooperLayers()
{
    mLooperLayerSubs.clear();
    auto drums = BuildLooperDrums();
    auto body = MakeSlot();
    auto signature = std::make_shared<std::string>("-");
    auto built = std::make_shared<bool>(false);
    auto layerScroll = std::make_shared<std::weak_ptr<el::port_base>>();
    // Each layer's level and balance sliders, kept so the engine's echo moves them in place.
    auto sliders = std::make_shared<
        std::vector<std::pair<std::string, std::pair<std::shared_ptr<ParamSlider>, std::shared_ptr<ParamSlider>>>>>();
    const bool oneLine = StageWidth() >= kOneLineLayers;

    auto rebuild = [this, body, signature, sliders, built, layerScroll, oneLine] {
        const auto& l = mState.looper;
        std::string s;

        for (const auto& layer : l.layers)
        {
            s += "|" + layer.id + layer.title + (layer.muted ? "m" : "") + (layer.solo ? "s" : "") +
                 (layer.recording ? "r" : "") + layer.presetName + (layer.toneChanged ? "t" : "") + layer.wetSource +
                 (layer.canRevert ? "v" : "") + std::to_string(static_cast<int>(layer.retoneProgress * 20.0));
        }

        if (s != *signature)
        {
            *signature = s;
            sliders->clear();
            std::vector<Ptr> rows;

            if (l.layers.empty())
            {
                auto none = std::make_shared<Text>(mTheme, Tr("looper.noLayersYetPressRec"), 12.0f);
                none->Colour(mTheme.TextSecondary());
                rows.push_back(FixedHeight(40, none));
            }
            else
            {
                const bool busy = std::any_of(l.layers.begin(), l.layers.end(), [](const auto& layer) {
                    return layer.recording || layer.retoneProgress >= 0.0;
                });
                auto all = std::make_shared<Button>(
                    mTheme, Tr("looper.reAmpAllWithThe"), [this] { mSession.Commands().RetoneLooperLayers({}); },
                    Button::Style::Plain);
                all->MinWidth(220).TextSize(10.5f).Enabled(!busy);
                rows.push_back(FixedHeight(34, Row({Middle(FixedHeight(28, all)), Stretch()})));
            }

            for (const auto& layer : l.layers)
            {
                const auto id = layer.id;
                const auto button = [this](const std::string& text, std::function<void()> onClick) {
                    auto b = std::make_shared<Button>(mTheme, text, std::move(onClick), Button::Style::Plain);
                    b->MinWidth(30).TextSize(10.5f);
                    return b;
                };
                auto swatch =
                    Fill(HueColour(guitarfx::uiclient::LooperLayerHue(layer)), std::make_shared<el::element>());
                auto title = button(layer.title.empty() ? id : layer.title, [this, id, current = layer.title] {
                    OpenPrompt(Tr("looper.renameLayer"), current, Tr("common.rename"),
                               [this, id](const std::string& text) {
                                   mSession.Commands().SetLooperLayer(id, {{"title", TruncateUtf8(text, 80)}});
                               });
                });
                title->Flexible(true).MinWidth(70).Alignment(HAlign::Left);
                title->AccessName(Tr("looper.layerName"));
                const bool retoning = layer.retoneProgress >= 0.0;
                const bool reamped = layer.wetSource == "reamp";
                auto tone = button(
                    retoning ? Tr("looper.reAmping",
                                  {{"retoneProgress", static_cast<int>(std::lround(layer.retoneProgress * 100.0))}})
                             : (layer.presetName.empty() ? std::string(Tr("common.tone")) : layer.presetName) +
                                   (layer.toneChanged ? " \xE2\x80\xA2" : "") + " \xE2\x86\xBB",
                    [this, id] { mSession.Commands().RetoneLooperLayers({id}); });
                tone->Flexible(true).MinWidth(80).Selected(reamped).Enabled(!layer.recording && !retoning);
                tone->Tooltip(reamped ? Tr("looper.reAmpedThroughThisPreset")
                                      : Tr("looper.playedThroughThisPresetClick"));
                Ptr titleSlot = oneLine ? FixedWidth(120, title) : static_cast<Ptr>(title);
                Ptr toneSlot = oneLine ? FixedWidth(140, tone) : static_cast<Ptr>(tone);
                std::vector<Ptr> first{Middle(FixedWidth(10, FixedHeight(18, swatch))), HGap(8), titleSlot, HGap(6),
                                       toneSlot};

                if (layer.canRevert)
                {
                    auto revert =
                        button("\xE2\x86\xBA", [this, id] { mSession.Commands().RetoneLooperLayers({id}, true); });
                    revert->Tooltip(Tr("looper.backToTheRecordedTone")).AccessName(Tr("looper.backToTheRecordedTone"));
                    first.insert(first.end(), {HGap(4), revert});
                }

                if (layer.recording)
                {
                    auto tag = std::make_shared<Text>(mTheme, Tr("looper.recording"), 11.0f, Weight::SemiBold);
                    tag->Colour(mTheme.Error());
                    first.insert(first.end(), {HGap(8), FixedWidth(70, tag)});
                }

                auto mute = button(
                    "M", [this, id, on = layer.muted] { mSession.Commands().SetLooperLayer(id, {{"muted", !on}}); });
                mute->Selected(layer.muted).Tooltip(Tr("common.mute")).AccessName(Tr("looper.muteLayer"));
                auto solo = button(
                    "S", [this, id, on = layer.solo] { mSession.Commands().SetLooperLayer(id, {{"solo", !on}}); });
                solo->Selected(layer.solo).Tooltip(Tr("common.solo")).AccessName(Tr("looper.soloLayer"));
                std::vector<Ptr> flags{mute, HGap(2), solo};

                if (!layer.recording)
                {
                    auto riff = button(Tr("common.riff"), [this, id] {
                        // The layer comes back as a take to save, in the riff dialog.
                        OpenRiffCapture(false);
                        mSession.Commands().ExportLooperLayer(id, "riff");
                    });
                    riff->Tooltip(Tr("looper.sendThisLayersDiTo"));
                    auto wav = button("WAV", [this, id] { mSession.Commands().ExportLooperLayer(id, "wetWav"); });
                    wav->Tooltip(Tr("looper.saveThisLayersSoundAs"));
                    flags.insert(flags.end(), {HGap(6), riff, HGap(2), wav});
                }

                auto remove = button("\xC3\x97", [this, id] { mSession.Commands().RemoveLooperLayer(id); });
                remove->Tooltip(Tr("looper.removeLayer")).AccessName(Tr("looper.removeLayer"));
                flags.insert(flags.end(), {HGap(6), remove});

                auto level = std::make_shared<ParamSlider>(mTheme, Tr("common.level"));
                std::weak_ptr<ParamSlider> weakLevel = level;
                level->onChange = [this, id, weakLevel](double v) {
                    const double lv = std::round(v * 200.0) / 100.0;

                    if (auto s = weakLevel.lock())
                    {
                        char text[24];
                        std::snprintf(text, sizeof(text), "%.0f%%", lv * 100.0);
                        s->SetValueText(text);
                        mSession.Repaint(*s);
                    }

                    mSession.Commands().SetLooperLayer(id, {{"level", lv}});
                };
                level->onRelease = [this, id, weakLevel] {
                    if (auto s = weakLevel.lock())
                    {
                        for (const auto& cur : mState.looper.layers)
                        {
                            if (cur.id == id)
                            {
                                char text[24];
                                std::snprintf(text, sizeof(text), "%.0f%%", cur.level * 100.0);
                                s->Update(cur.level / 2.0, text);
                                mSession.Repaint(*s);
                                break;
                            }
                        }
                    }
                };
                level->onReset = [this, id] { mSession.Commands().SetLooperLayer(id, {{"level", 1.0}}); };

                auto balance = std::make_shared<ParamSlider>(mTheme, Tr("common.balance"));
                std::weak_ptr<ParamSlider> weakBalance = balance;
                balance->onChange = [this, id, weakBalance](double v) {
                    const double bal = std::round(v * 200.0) / 100.0 - 1.0;

                    if (auto s = weakBalance.lock())
                    {
                        s->SetValueText(BalanceText(bal));
                        mSession.Repaint(*s);
                    }

                    mSession.Commands().SetLooperLayer(id, {{"balance", bal}});
                };
                balance->onRelease = [this, id, weakBalance] {
                    if (auto s = weakBalance.lock())
                    {
                        for (const auto& cur : mState.looper.layers)
                        {
                            if (cur.id == id)
                            {
                                s->Update((cur.balance + 1.0) / 2.0, BalanceText(cur.balance));
                                mSession.Repaint(*s);
                                break;
                            }
                        }
                    }
                };
                balance->onReset = [this, id] { mSession.Commands().SetLooperLayer(id, {{"balance", 0.0}}); };
                sliders->push_back({id, {level, balance}});

                if (oneLine)
                {
                    // As the web's row: the name and tone, Level and Balance, then the flags.
                    rows.push_back(FixedHeight(52, Row({Middle(FixedHeight(30, Tight(first))), HGap(16),
                                                        FixedWidth(170, level), HGap(12), FixedWidth(170, balance),
                                                        HGap(16), Middle(FixedHeight(30, Tight(flags))), Stretch()})));
                    rows.push_back(VGap(3));
                }
                else
                {
                    first.push_back(HGap(6));
                    first.insert(first.end(), flags.begin(), flags.end());
                    rows.push_back(FixedHeight(30, Row(first)));
                    rows.push_back(FixedHeight(52, Row({HGap(18), level, HGap(12), balance})));
                    rows.push_back(VGap(6));
                }

                rows.push_back(FixedHeight(1, Fill(mTheme.Text().opacity(0.08f), std::make_shared<el::element>())));
                rows.push_back(VGap(oneLine ? 4.0f : 6.0f));
            }

            // A gutter at the right for the scroll bar.
            Fill(*body, KeptVScroll(Pad(0, 0, 14, 0, Col(rows)), *layerScroll));

            // The first build is laid out with the strip it is in.
            if (*built)
            {
                mSession.View().layout(*body);
            }
        }

        *built = true;

        // The sliders follow the engine, except the one under the pointer.
        for (const auto& [id, pair] : *sliders)
        {
            for (const auto& layer : l.layers)
            {
                if (layer.id != id)
                {
                    continue;
                }

                char text[24];
                std::snprintf(text, sizeof(text), "%.0f%%", layer.level * 100.0);

                if (!pair.first->Dragging())
                {
                    pair.first->Update(layer.level / 2.0, text);
                    mSession.Repaint(*pair.first);
                }

                if (!pair.second->Dragging())
                {
                    pair.second->Update((layer.balance + 1.0) / 2.0, BalanceText(layer.balance));
                    mSession.Repaint(*pair.second);
                }
            }
        }
    };

    mLooperLayerSubs.push_back(mSession.Client().Subscribe(Topic::Looper, rebuild));
    rebuild();
    // A rule between the strip's row and the drums, and one between them and the layers.
    const auto rule = [this] {
        return FixedHeight(1, Fill(mTheme.Text().opacity(0.08f), std::make_shared<el::element>()));
    };
    return Col({rule(), VGap(4), drums, rule(), VGap(4), body});
}

bool Shell::CloseLooperMenu(int menu)
{
    const auto layer = mLooperMenuLayer.lock();

    if (!layer || layer != mOverlay)
    {
        mLooperMenu = 0;
        return false;
    }

    if (menu == 0 || mLooperMenu != menu)
    {
        return false;
    }

    CloseOverlay();
    mLooperMenu = 0;
    return true;
}

void Shell::ShowLooperMenu(int menu, Ptr body, el::rect anchor, float width, float height)
{
    // Up from its button, as the web's .looper-options-body and .looper-projects-body; a tap on
    // the strip goes to the strip and leaves it open.
    ShowPopover(PadXY(12, 10, std::move(body)), anchor, width, height, true, mLooperStripRect);
    mLooperMenu = menu;
    mLooperMenuLayer = mOverlay;
}

void Shell::OpenLooperLoops()
{
    if (CloseLooperMenu(1))
    {
        return;
    }

    mSession.Commands().GetLooperProjects();

    if (!mState.riffs.known)
    {
        mSession.Commands().GetRiffLibrary();
    }

    auto body = MakeSlot();
    auto signature = std::make_shared<std::string>("-");

    auto rebuild = [this, body, signature] {
        const auto& l = mState.looper;
        std::string s =
            std::string(l.recoverable ? "R" : "-") + (l.dirty ? "d" : "") + (l.layerCount > 0 ? "l" : "") + l.projectId;

        for (const auto& p : l.projects)
        {
            s += "|" + p.id + p.title + std::to_string(p.layerCount);
        }

        for (const auto& r : mState.riffs.riffs)
        {
            s += "|" + r.id + std::to_string(r.takes.size());
        }

        if (s == *signature)
        {
            return;
        }

        *signature = s;

        const auto button = [this](const std::string& text, std::function<void()> onClick) {
            auto b = std::make_shared<Button>(mTheme, text, std::move(onClick), Button::Style::Plain);
            b->MinWidth(60).TextSize(11.0f);
            return b;
        };
        const auto heading = [this](const char* text) {
            auto t = std::make_shared<Text>(mTheme, text, 10.0f, Weight::SemiBold);
            t->Colour(mTheme.TextMuted());
            return FixedHeight(24, t);
        };
        std::vector<Ptr> rows;

        if (l.recoverable)
        {
            // As the web's .looper-project-recover: the note in high-contrast dub colour, its buttons under it.
            auto note = std::make_shared<Text>(mTheme, Tr("looper.theLastSessionEndedWith"), 12.0f);
            note->Colour(mTheme.Pick(LooperDisplayFace::kDub, el::rgba(176, 114, 10, 255)));
            rows.push_back(FixedHeight(22, note));
            rows.push_back(FixedHeight(
                36, Row({button(Tr("looper.recover"),
                                [this] {
                                    mSession.Commands().RecoverLooperSession();
                                    CloseOverlay();
                                }),
                         HGap(4), button(Tr("common.discard"), [this] { mSession.Commands().DismissLooperRecovery(); }),
                         Stretch()})));
            rows.push_back(VGap(8));
        }

        rows.push_back(heading(TrUpper("looper.savedLoops")));

        if (l.projects.empty())
        {
            auto none = std::make_shared<Text>(mTheme, Tr("looper.noSavedLoopsYet"), 12.0f);
            none->Colour(mTheme.TextSecondary());
            rows.push_back(FixedHeight(28, none));
        }

        for (const auto& p : l.projects)
        {
            // As the web's row: the name opens it, then what it holds, then a x deletes it.
            const std::string titleText = p.title.empty() ? std::string(Tr("common.untitledLoop")) : p.title;
            auto open = std::make_shared<Button>(
                mTheme, titleText,
                [this, id = p.id] {
                    if (!mState.looper.dirty)
                    {
                        mSession.Commands().LoadLooperProject(id);
                        CloseOverlay();
                        return;
                    }

                    const auto load = [this, id] { mSession.Commands().LoadLooperProject(id); };
                    AskToSave(
                        Tr("looper.saveTheLoopPlayingFirst"),
                        [this, load] {
                            mSession.Commands().SaveLooperProject("");
                            mOnceSaved = OnceSaved{[this] { return !mState.looper.dirty; }, load, UiSession::Now()};
                        },
                        load);
                },
                Button::Style::Plain);
            open->Flexible(true).MinWidth(80).TextSize(11.0f).Alignment(HAlign::Left);
            open->Selected(p.id == l.projectId);
            open->Tooltip(Tr("common.open"));
            std::string detail = Tr("looper.layers3", {{"lengthSec", Seconds(p.lengthSec)}, {"count", p.layerCount}});

            if (p.bars > 0)
            {
                detail += Tr("looper.bars3", {{"bars", p.bars}});
            }

            auto meta = std::make_shared<Text>(mTheme, detail, 11.0f);
            meta->Colour(mTheme.TextSecondary());
            auto remove = std::make_shared<Button>(
                mTheme, "\xC3\x97",
                [this, id = p.id, titleText] {
                    OpenConfirm(Tr("common.deleteLoop"), Tr("looper.isDeleted", {{"titleText", titleText}}),
                                Tr("common.delete"), [this, id] {
                                    mSession.Commands().DeleteLooperProject(id);
                                    mSession.View().post([this, alive = mAlive] {
                                        if (*alive)
                                        {
                                            OpenLooperLoops();
                                        }
                                    });
                                });
                },
                Button::Style::Plain);
            remove->MinWidth(28).TextSize(12.0f);
            remove->Tooltip(Tr("common.delete"));
            remove->AccessName(Tr("common.deleteLoop"));
            rows.push_back(FixedHeight(34, Row({Middle(FixedHeight(28, open)), HGap(8), FixedWidth(140, meta), HGap(4),
                                                Middle(FixedHeight(28, remove))})));
        }

        rows.push_back(VGap(8));
        rows.push_back(heading(TrUpper("looper.addARiffAsA")));

        if (mState.riffs.riffs.empty())
        {
            auto none = std::make_shared<Text>(mTheme, Tr("looper.noRiffsInTheLibrary"), 12.0f);
            none->Colour(mTheme.TextSecondary());
            rows.push_back(FixedHeight(28, none));
        }

        for (const auto& riff : mState.riffs.riffs)
        {
            // The preferred take, else the last, as the web UI's Loops menu picks it.
            std::string takeId;

            for (const auto& take : riff.takes)
            {
                if (take.id == riff.preferredTakeId)
                {
                    takeId = take.id;
                }
            }

            if (takeId.empty() && !riff.takes.empty())
            {
                takeId = riff.takes.back().id;
            }

            if (takeId.empty())
            {
                continue;
            }

            auto title =
                std::make_shared<Text>(mTheme, riff.title.empty() ? std::string(Tr("common.riff")) : riff.title, 12.0f);
            auto add = button(Tr("common.add"), [this, takeId] {
                mSession.Commands().AddRiffAsLooperLayer(takeId);
                CloseOverlay();
            });
            rows.push_back(FixedHeight(32, Row({title, Stretch(), add})));
        }

        Fill(*body, VScroll(Pad(0, 0, 14, 0, Col(rows))));
        mSession.View().layout();
        mSession.View().refresh();
    };

    // Up to half the window, as the web's max-height: 50vh, the rest scrolled.
    const auto& l = mState.looper;
    const float listed = (l.recoverable ? 66.0f : 0.0f) + 24.0f + std::max<float>(1.0f, l.projects.size()) * 34.0f +
                         32.0f + std::max<float>(1.0f, mState.riffs.riffs.size()) * 32.0f + 20.0f;
    ShowLooperMenu(1, body, mLooperLoopsRect, 440.0f, std::clamp(listed, 180.0f, std::floor(ViewSize().y * 0.5f)));
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Looper, rebuild));
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Riffs, rebuild));
    rebuild();
}

std::vector<std::shared_ptr<Button>> Shell::LooperExportButtons()
{
    // The loop as files: its mix, once round or a few times, or each layer.
    const auto button = [this](const std::string& text, const std::string& tip, const char* as, int repeats) {
        auto b = std::make_shared<Button>(
            mTheme, text,
            [this, as, repeats] {
                CloseOverlay();
                mSession.Commands().ExportLooperProject(as, repeats);
            },
            Button::Style::Plain);
        b->MinWidth(64).TextSize(11.0f).Tooltip(tip);
        b->Enabled(mState.looper.layerCount > 0);
        return b;
    };
    const int times = shared::kLooperExportRepeats;
    return {button(Tr("looper.exportMix"), Tr("looper.exportMixTip"), "mix", 1),
            button(Tr("looper.exportMixTimes", {{"count", times}}), Tr("looper.exportMixTimesTip", {{"count", times}}),
                   "mix", times),
            button(Tr("looper.exportEachLayer"), Tr("looper.exportEachLayerTip"), "stems", 1)};
}

void Shell::OpenLooperExport()
{
    if (CloseLooperMenu(3))
    {
        return;
    }

    const auto buttons = LooperExportButtons();
    std::vector<Ptr> rows;

    for (const auto& b : buttons)
    {
        rows.push_back(FixedHeight(34, Middle(FixedHeight(28, b))));
    }

    ShowLooperMenu(3, Col(rows), mLooperExportRect, 170.0f, 122.0f);
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Looper, [this, buttons] {
        for (const auto& b : buttons)
        {
            b->Enabled(mState.looper.layerCount > 0);
            mSession.Repaint(*b);
        }
    }));
}

void Shell::OpenLooperOptions()
{
    if (CloseLooperMenu(2))
    {
        return;
    }

    std::vector<Ptr> page;
    std::vector<std::function<void()>> syncs;
    const auto label = [this](const char* text) {
        auto l = std::make_shared<Text>(mTheme, text, 12.0f);
        l->Colour(mTheme.TextSecondary());
        return FixedWidth(150, l);
    };
    // A row of options, one lit, each sending its value.
    const auto choice = [&](const char* title, std::vector<std::pair<std::string, nlohmann::json>> options,
                            const char* key, std::function<nlohmann::json()> current) {
        std::vector<Ptr> row{label(title)};
        auto buttons = std::make_shared<std::vector<std::pair<std::shared_ptr<Button>, nlohmann::json>>>();

        for (const auto& option : options)
        {
            const nlohmann::json value = option.second;
            auto b = std::make_shared<Button>(
                mTheme, option.first, [this, key, value] { mSession.Commands().SetLooper({{key, value}}); },
                Button::Style::Plain);
            b->MinWidth(64).TextSize(11.0f);
            buttons->push_back({b, value});
            row.push_back(b);
            row.push_back(HGap(4));
        }

        row.push_back(Stretch());
        page.push_back(FixedHeight(40, Row(row)));
        syncs.push_back([buttons, current] {
            const auto now = current();

            for (auto& entry : *buttons)
            {
                entry.first->Selected(entry.second == now);
            }
        });
    };
    const auto& s = [this]() -> const guitarfx::uiclient::LooperSettings& { return mState.looper.settings; };

    // The compact strip has no room for Save and Export, nor always for Redo and Clear: they are here.
    if (!mWide)
    {
        const auto action = [this](const char* text, std::function<void()> onClick) {
            auto b = std::make_shared<Button>(mTheme, text, std::move(onClick), Button::Style::Plain);
            b->MinWidth(64).TextSize(11.0f);
            return b;
        };
        auto redo = action(Tr("common.redo"), [this] { mSession.Commands().LooperCommand("redo"); });
        auto clear = action(Tr("common.clear"), [this] { ClearLooperWithConfirm(); });
        auto save = action(Tr("looper.save"), [this] { SaveLooperWithPrompt(); });
        page.push_back(
            FixedHeight(40, Row({label(Tr("common.loop")), redo, HGap(4), clear, HGap(4), save, Stretch()})));
        syncs.push_back([this, redo, clear, save] {
            const auto& l = mState.looper;
            redo->Enabled(l.canRedo);
            clear->Enabled(l.state != "empty" || l.canRedo);
            save->Enabled(l.layerCount > 0);
        });

        const auto exports = LooperExportButtons();
        std::vector<Ptr> row{label(Tr("common.export"))};

        for (const auto& b : exports)
        {
            row.insert(row.end(), {b, HGap(4)});
        }

        row.push_back(Stretch());
        page.push_back(FixedHeight(40, Row(row)));
        syncs.push_back([this, exports] {
            for (const auto& b : exports)
            {
                b->Enabled(mState.looper.layerCount > 0);
            }
        });
    }

    choice(Tr("common.start"), {{Tr("looper.onPress"), "press"}, {Tr("looper.armed"), "armed"}}, "start",
           [s] { return nlohmann::json(s().start); });
    choice(Tr("common.length"), {{Tr("looper.free"), "free"}, {Tr("looper.bars2"), "bars"}}, "length",
           [s] { return nlohmann::json(s().length); });
    {
        auto count = std::make_shared<Text>(mTheme, "", 12.0f, Weight::SemiBold);
        count->Alignment(HAlign::Centre);
        const auto step = [this](int by) {
            mSession.Commands().SetLooper(
                {{"bars", std::clamp(mState.looper.settings.bars + by, 1, shared::kLooperMaxBars)}});
        };
        auto fewer = std::make_shared<Button>(mTheme, "-", [step] { step(-1); }, Button::Style::Plain);
        auto more = std::make_shared<Button>(mTheme, "+", [step] { step(1); }, Button::Style::Plain);
        fewer->MinWidth(30).Tooltip(Tr("looper.fewerBars")).AccessName(Tr("looper.fewerBars"));
        more->MinWidth(30).Tooltip(Tr("looper.moreBars")).AccessName(Tr("looper.moreBars"));
        page.push_back(
            FixedHeight(40, Row({label(Tr("looper.barsABarsLoop")), fewer, FixedWidth(70, count), more, Stretch()})));
        syncs.push_back([this, count] { count->Set(std::to_string(mState.looper.settings.bars)); });
    }
    {
        // Tempo chip in Options so it remains reachable on narrow/compact windows.
        auto tempoBtn = std::make_shared<Button>(mTheme, "", [this] { OpenMetronome(); }, Button::Style::Plain);
        tempoBtn->MinWidth(110).TextSize(11.0f);
        page.push_back(FixedHeight(40, Row({label(Tr("common.tempo")), tempoBtn, Stretch()})));
        syncs.push_back([this, tempoBtn] {
            const auto& l = mState.looper;
            tempoBtn->Set(TempoText(mState)).Selected(l.tempoLocked);
            tempoBtn->Tooltip(l.tempoLocked ? Tr("looper.tempoLockedToTheLoop") : Tr("looper.openTheMetronome"));
        });
    }
    {
        // The strip's Click: the metronome, which a Bars loop counts against.
        const auto onOff = [this](const char* text, bool on) {
            auto b = std::make_shared<Button>(
                mTheme, text, [this, on] { mSession.Commands().SetMetronomeEnabled(on); }, Button::Style::Plain);
            b->MinWidth(64).TextSize(11.0f);
            return b;
        };
        auto on = onOff(Tr("common.on2"), true);
        auto off = onOff(Tr("common.off"), false);
        page.push_back(FixedHeight(40, Row({label(Tr("common.click")), on, HGap(4), off, Stretch()})));
        syncs.push_back([this, on, off] {
            on->Selected(mState.looper.click);
            off->Selected(!mState.looper.click);
        });
    }
    choice(Tr("common.countIn"),
           {{Tr("common.none"), 0}, {Tr("looper.bars", {{"count", 1}}), 1}, {Tr("looper.bars", {{"count", 2}}), 2}},
           "countInBars", [s] { return nlohmann::json(s().countInBars); });
    {
        // A tick box, as the web's.
        auto box = std::make_shared<CheckBox>(mTheme, Tr("looper.clickWhileRecording2"), 12.0f);
        box->onClick = [this] {
            mSession.Commands().SetLooper({{"clickWhileRecording", !mState.looper.settings.clickWhileRecording}});
        };
        page.push_back(FixedHeight(36, Row({Middle(box), Stretch()})));
        syncs.push_back([this, box] { box->Set(mState.looper.settings.clickWhileRecording); });
    }
    choice(Tr("looper.afterABarsTake"), {{Tr("common.play"), "play"}, {Tr("looper.overdub"), "overdub"}}, "afterRecord",
           [s] { return nlohmann::json(s().afterRecord); });
    {
        std::vector<std::pair<std::string, nlohmann::json>> seconds;
        std::vector<std::pair<std::string, nlohmann::json>> budgets;

        for (const int n : shared::kLooperMaxSecondsOptions)
        {
            seconds.push_back({std::to_string(n) + " s", n});
        }

        for (const int mb : shared::kLooperMemoryBudgetOptions)
        {
            budgets.push_back(
                {mb < 1024 ? Tr("common.mb", {{"bytes", mb}}) : Tr("looper.gb", {{"value", mb / 1024}}), mb});
        }

        choice(Tr("looper.longestLoop"), std::move(seconds), "maxSeconds",
               [s] { return nlohmann::json(s().maxSeconds); });
        choice(Tr("looper.memoryLimit"), std::move(budgets), "memoryBudgetMb",
               [s] { return nlohmann::json(s().memoryBudgetMb); });
    }
    {
        auto levelText = std::make_shared<Text>(mTheme, "", 12.0f, Weight::SemiBold);
        levelText->Alignment(HAlign::Centre);
        const auto stepLevel = [this](double by) {
            const double next = std::clamp(std::round((mState.looper.settings.level + by) * 20.0) / 20.0, 0.0, 2.0);
            mSession.Commands().SetLooper({{"level", next}});
        };
        auto quieter = std::make_shared<Button>(mTheme, "-", [stepLevel] { stepLevel(-0.05); }, Button::Style::Plain);
        auto louder = std::make_shared<Button>(mTheme, "+", [stepLevel] { stepLevel(0.05); }, Button::Style::Plain);
        quieter->MinWidth(30).Tooltip(Tr("looper.quieter")).AccessName(Tr("looper.quieterLoopLevel"));
        louder->MinWidth(30).Tooltip(Tr("looper.louder")).AccessName(Tr("looper.louderLoopLevel"));
        page.push_back(FixedHeight(
            40, Row({label(Tr("looper.loopLevel")), quieter, FixedWidth(70, levelText), louder, Stretch()})));
        syncs.push_back([this, levelText] {
            char text[24];
            std::snprintf(text, sizeof(text), "%.0f%%", mState.looper.settings.level * 100.0);
            levelText->Set(text);
        });
    }
    {
        auto thrText = std::make_shared<Text>(mTheme, "", 12.0f, Weight::SemiBold);
        thrText->Alignment(HAlign::Centre);
        const auto stepThr = [this](double by) {
            const double next = std::clamp(std::round(mState.looper.settings.armThresholdDb + by),
                                           shared::kLooperArmThresholdMin, shared::kLooperArmThresholdMax);
            mSession.Commands().SetLooper({{"armThresholdDb", next}});
        };
        auto lower = std::make_shared<Button>(mTheme, "-", [stepThr] { stepThr(-2.0); }, Button::Style::Plain);
        auto higher = std::make_shared<Button>(mTheme, "+", [stepThr] { stepThr(2.0); }, Button::Style::Plain);
        lower->MinWidth(30).Tooltip(Tr("looper.lowerArmThreshold")).AccessName(Tr("looper.lowerArmThreshold"));
        higher->MinWidth(30).Tooltip(Tr("looper.higherArmThreshold")).AccessName(Tr("looper.higherArmThreshold"));
        page.push_back(FixedHeight(
            40, Row({label(Tr("looper.armThreshold")), lower, FixedWidth(70, thrText), higher, Stretch()})));
        syncs.push_back([this, thrText] {
            char text[24];
            std::snprintf(text, sizeof(text), "%.0f dB", mState.looper.settings.armThresholdDb);
            thrText->Set(text);
        });
    }

    auto offset = std::make_shared<Text>(mTheme, "", 12.0f, Weight::SemiBold);
    offset->Alignment(HAlign::Centre);
    const auto nudge = [this](double by) {
        const double next = std::clamp(mState.looper.settings.alignOffsetMs + by, shared::kLooperAlignOffsetMin,
                                       shared::kLooperAlignOffsetMax);
        mSession.Commands().SetLooper({{"alignOffsetMs", next}});
    };
    auto earlier = std::make_shared<Button>(mTheme, "-", [nudge] { nudge(-1.0); }, Button::Style::Plain);
    auto later = std::make_shared<Button>(mTheme, "+", [nudge] { nudge(1.0); }, Button::Style::Plain);
    earlier->MinWidth(30).Tooltip(Tr("looper.earlierTimingOffset")).AccessName(Tr("looper.earlierTimingOffset"));
    later->MinWidth(30).Tooltip(Tr("looper.laterTimingOffset")).AccessName(Tr("looper.laterTimingOffset"));
    page.push_back(
        FixedHeight(40, Row({label(Tr("looper.timingOffset")), earlier, FixedWidth(70, offset), later, Stretch()})));
    auto memory = std::make_shared<Text>(mTheme, "", 11.0f);
    memory->Colour(mTheme.TextMuted());
    page.push_back(FixedHeight(24, memory));
    syncs.push_back([this, offset, memory] {
        char text[48];
        std::snprintf(text, sizeof(text), "%+.0f ms", mState.looper.settings.alignOffsetMs);
        offset->Set(text);
        memory->Set(Tr("looper.mbInUse", {{"memoryMb", static_cast<int>(std::lround(mState.looper.memoryMb))},
                                          {"memoryBudgetMb", mState.looper.settings.memoryBudgetMb}}));
    });

    // Tall enough for every row; a shorter window scrolls it (with scrollbar gutter).
    ShowLooperMenu(2, VScroll(Pad(0, 0, 14, 0, Col(page))), mLooperOptionsRect, 500.0f,
                   std::min(std::floor(ViewSize().y * 0.7f), mWide ? 516.0f : 556.0f));

    // Redrawn only when an option, the memory or what the loop allows moved: the looper reports
    // several times a second while it plays.
    auto shown = std::make_shared<std::string>();
    auto sync = [this, syncs, shown] {
        const auto& l = mState.looper;
        const auto& o = l.settings;
        const auto now = o.start + o.length + std::to_string(o.bars) + "|" + std::to_string(o.countInBars) +
                         (o.clickWhileRecording ? "c" : "") + o.afterRecord + std::to_string(o.maxSeconds) + "|" +
                         std::to_string(o.memoryBudgetMb) + "|" + std::to_string(static_cast<int>(o.level * 100.0)) +
                         "|" + std::to_string(static_cast<int>(o.armThresholdDb)) + "|" +
                         std::to_string(static_cast<int>(o.alignOffsetMs)) + "|" +
                         std::to_string(static_cast<int>(l.memoryMb)) + "|" + (l.click ? "k" : "") +
                         (l.tempoLocked ? "t" : "") + std::to_string(static_cast<int>(l.tempoBpm)) + "|" +
                         std::to_string(static_cast<int>(mState.metronome.bpm)) + "|" + (l.canRedo ? "r" : "") +
                         (l.state == "empty" ? "e" : "") + (l.layerCount > 0 ? "l" : "");

        if (now == *shown)
        {
            return;
        }

        *shown = now;

        for (const auto& f : syncs)
        {
            f();
        }

        mSession.View().refresh();
    };
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Looper, sync));
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Metronome, sync));
    sync();
}

void Shell::ClearLooperWithConfirm()
{
    if (!mState.looper.dirty)
    {
        mSession.Commands().LooperCommand("clear");
        return;
    }

    OpenConfirm(Tr("looper.clearTheLoop"), Tr("looper.thisLoopHasNotBeen"), Tr("common.clear"),
                [this] { mSession.Commands().LooperCommand("clear"); });
}

void Shell::SaveLooperWithPrompt()
{
    const auto& looper = mState.looper;
    OpenPrompt(Tr("common.saveLoop"),
               looper.projectTitle.empty() ? std::string(Tr("common.loop")) : looper.projectTitle, Tr("common.save"),
               [this](const std::string& title) { mSession.Commands().SaveLooperProject(Trimmed(title)); });
}
} // namespace nanoq::ui
