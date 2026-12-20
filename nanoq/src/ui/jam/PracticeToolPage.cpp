// The Jam tab's Practice Tool, as the web UI draws it (the practice-tool section of
// ui-components/panels/jam-panel.html, css/practice-tool.css): the project bar, the track's
// waveform with its loops, the transport, the loop list beside the four faders, and the links kept
// with a saved project. The EQ opens in its own dialog, as the web UI's modal.
//
// The engine plays the track (PracticeToolService); loops, faders, the EQ and projects are the
// shared uiclient::PracticeTool's, which keeps them in the web UI's own settings. The playhead,
// the clock and the faders are bound (mLive) and move in place; the section is rebuilt only
// when what it lists changes, and never under a drag on the waveform or a fader.

#include "ui/shell/Shell.h"
#include "Log.h"
#include "Paths.h"
#include "WebView.h"

#include "ui/UiText.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/input/Focus.h"
#include "ui/performance/MetronomeWidgets.h"
#include "ui/widgets/DragScroll.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/Looper.h"
#include "uiclient/UiShared.generated.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstring>

namespace nanoq::ui
{
namespace practice = guitarfx::uiclient::practice;
using practice::Fader;

/// Empty slot in the Practice Tool layout where the native alphaTab WebView sits when visible.
class PracticeTabSlot final : public el::element
{
  public:
    PracticeTabSlot(const Theme& theme, float height, std::string text)
        : mTheme(theme), mHeight(height), mText(std::move(text))
    {
    }

    [[nodiscard]] std::optional<el::rect> Bounds() const
    {
        return mBounds;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{200.0f, mHeight}, {el::full_extent, mHeight}};
    }

    void draw(const el::context& ctx) override
    {
        mBounds = ctx.bounds;
        auto& cnv = ctx.canvas;
        cnv.fill_style(el::rgba(253, 253, 251, 255));
        cnv.fill_round_rect(ctx.bounds, 8.0f);
        cnv.stroke_style(mTheme.Border().opacity(0.65f));
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(ctx.bounds.inset(0.5f, 0.5f), 8.0f);
        FillText(cnv, mText, Font(Weight::Regular).size(12.0f), el::rgba(80, 88, 100, 255), ctx.bounds, HAlign::Centre);
    }

  private:
    const Theme& mTheme;
    float mHeight = 420.0f;
    std::string mText;
    std::optional<el::rect> mBounds;
};

namespace
{
std::filesystem::path FindAlphaTabDir()
{
    std::error_code ec;

    for (const auto& base : nanoq::ResourceCandidates())
    {
        const auto dir = base / "ui" / "alphatab";

        if (std::filesystem::is_regular_file(dir / "alphaTab.min.js", ec))
        {
            return dir;
        }
    }

    return {};
}

std::string BuildAlphaTabViewerHtml()
{
#if defined(_WIN32)
    const char* assetBase = "https://nanoq.local/";
#else
    const char* assetBase = "./";
#endif
    std::string html = R"HTML(<!doctype html>
<html>
<head>
<meta charset="utf-8">
<style>
  html, body { margin: 0; padding: 0; background: #fdfdfb; color: #1b2230; font-family: system-ui, -apple-system, sans-serif; height: 100%; overflow: auto; }
  #surface { position: relative; min-height: 100%; padding: 6px; box-sizing: border-box; }
  #status { padding: 18px; text-align: center; font-size: 13px; color: #566074; }
  .at-cursor-bar { background: rgba(255, 196, 64, 0.22); }
  .at-cursor-beat { width: 3px; background: rgba(64, 120, 220, 0.78); }
  .at-highlight * { fill: #2a62c9; stroke: #2a62c9; }
</style>
<script src=")HTML";
    html += assetBase;
    html += R"HTML(alphaTab.min.js"></script>
</head>
<body>
<div id="status">Loading tablature…</div>
<div id="surface"></div>
<script>
(function() {
  const assetBase = ")HTML";
    html += assetBase;
    html += R"HTML(";
  function post(obj) {
    const s = JSON.stringify(obj);
    if (window.chrome && window.chrome.webview) {
      window.chrome.webview.postMessage(s);
    } else if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.nanoq) {
      window.webkit.messageHandlers.nanoq.postMessage(s);
    }
  }

  let api = null;
  let scoreLoaded = false;

  function staveProfile(mode) {
    if (mode === 'score') return alphaTab.StaveProfile.Score;
    if (mode === 'scoretab') return alphaTab.StaveProfile.ScoreTab;
    return alphaTab.StaveProfile.Tab;
  }

  function ensureApi(staves) {
    if (api) return api;
    const surface = document.getElementById('surface');
    const settings = {
      core: {
        useWorkers: false,
        fontDirectory: assetBase + 'font/',
      },
      display: {
        staveProfile: staveProfile(staves || 'tab'),
      },
      player: {
        enablePlayer: true,
        enableCursor: true,
        enableUserInteraction: true,
        outputMode: alphaTab.PlayerOutputMode.WebAudioAudioWorklets,
      },
    };
    api = new alphaTab.AlphaTabApi(surface, settings);
    api.scoreLoaded.on(function(score) {
      scoreLoaded = true;
      document.getElementById('status').style.display = 'none';
      const tracks = (score.tracks || []).map(function(t, i) { return t.name || ('Track ' + (i + 1)); });
      post({ type: 'tracks', tracks: tracks });
    });
    api.beatMouseDown.on(function(beat) {
      if (!api || !api.tickCache || !beat) return;
      try {
        const lookup = api.tickCache.findBeat(new Set(api.tracks.map(function(t) { return t.index; })), beat.absolutePlaybackStart);
        if (lookup && typeof lookup.start === 'number') {
          post({ type: 'seek', ms: lookup.start });
        }
      } catch (e) {}
    });
    api.error.on(function(err) {
      document.getElementById('status').style.display = 'block';
      document.getElementById('status').textContent = 'Unable to render tablature: ' + (err && err.message ? err.message : String(err));
      post({ type: 'error', message: String(err && err.message ? err.message : err) });
    });
    return api;
  }

  window.__tabLoad = function(b64, trackIdx, staves) {
    try {
      const bin = atob(b64);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      const a = ensureApi(staves);
      a.settings.display.staveProfile = staveProfile(staves);
      a.updateSettings();
      scoreLoaded = false;
      document.getElementById('status').style.display = 'block';
      document.getElementById('status').textContent = 'Rendering score…';
      a.load(bytes, [trackIdx || 0]);
    } catch (e) {
      document.getElementById('status').style.display = 'block';
      document.getElementById('status').textContent = 'Failed to load tab: ' + e;
    }
  };

  window.__tabSetTrack = function(idx) {
    if (!api || !api.score || !api.score.tracks || !api.score.tracks[idx]) return;
    api.renderTracks([api.score.tracks[idx]]);
  };

  window.__tabSetStaves = function(mode) {
    if (!api) return;
    api.settings.display.staveProfile = staveProfile(mode);
    api.updateSettings();
    api.render();
  };

  window.__tabTick = function(ms) {
    if (!api || !scoreLoaded) return;
    try {
      if (api.player && typeof api.player.timePosition === 'number') {
        api.timePosition = ms;
      }
    } catch (e) {}
  };

  post({ type: 'ready' });
})();
</script>
</body>
</html>)HTML";
    return html;
}
} // namespace

namespace
{
constexpr float kWaveHeight = 168.0f; // .practice-tool-waveform
constexpr float kStemWaveHeight = 46.0f;
constexpr float kHandleReach = 8.0f; // how near a press must be to an edge to move it

/// The track's two channels as lanes, the loops over them, and the playhead (the web UI's
/// waveform/render.ts as the Practice Tool calls it). A press and release seeks; a sweep marks a
/// range for a new loop; the picked loop's edges (or the marked range's) drag.
class PracticeWave final : public el::element, public Drawn, public Focusable
{
  public:
    struct Band
    {
        double start = 0.0, end = 0.0;
        bool active = false;
        bool operator==(const Band&) const = default;
    };

    explicit PracticeWave(const Theme& theme) : mTheme(theme)
    {
    }

    void Track(std::vector<float> left, std::vector<float> right, double duration)
    {
        mLeft = std::move(left);
        mRight = std::move(right);
        mDuration = duration;
    }

    /// The loops, and the range marked for the next one. Ignored while a drag is changing them.
    void Ranges(std::vector<Band> bands, std::optional<std::pair<double, double>> candidate)
    {
        if (mMode != Mode::None)
        {
            return;
        }

        mBands = std::move(bands);
        mCandidate = std::move(candidate);
    }

    void Playhead(double seconds)
    {
        mPlayhead = seconds;
    }

    void Marker(std::optional<double> seconds)
    {
        mMarker = seconds;
    }

    /// A track held over the page (.is-drag-over): a blue wash and edge over the waveform.
    void DragOver(bool over)
    {
        mDragOver = over;
    }

    [[nodiscard]] bool Dragging() const
    {
        return mMode != Mode::None;
    }

    std::function<void(double seconds)> onSeek;
    /// The picked loop's edges or the marked range moved; `done` once the drag ends.
    std::function<void(double start, double end, bool done)> onRange;
    /// A sweep begun outside the picked loop: it lets the loop go first.
    std::function<void()> onSweepOutside;

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{120.0f, kWaveHeight}, {el::full_extent, kWaveHeight}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        cnv.fill_style(mTheme.Pick(el::rgba(0, 0, 0, 80), el::rgba(0, 0, 0, 18)));
        cnv.fill_round_rect(b, 8.0f);

        if (mDragOver)
        {
            cnv.fill_style(el::rgba(104, 142, 255, 26));
            cnv.fill_round_rect(b, 8.0f);
            cnv.stroke_style(el::rgba(125, 182, 255, 184));
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 8.0f);
        }

        if (!HasAudio())
        {
            FillText(cnv, Tr("practice.dropAWavAiffOr"), Font(Weight::Regular).size(12.0f), mTheme.TextMuted(), b,
                     HAlign::Centre);
            return;
        }

        const auto x = [&](double seconds) {
            return b.left + static_cast<float>(std::clamp(seconds / mDuration, 0.0, 1.0)) * b.width();
        };

        // The loops not picked, faintly; the picked one tinted, the marked range lighter.
        for (const auto& band : mBands)
        {
            if (!band.active)
            {
                cnv.fill_style(mTheme.Text().opacity(0.05f));
                cnv.fill_rect(el::rect{x(band.start), b.top, x(band.end), b.bottom});
            }
        }

        // Two lanes, each mirrored about its own middle (a backing track is genuinely stereo).
        const auto lane = [&](const std::vector<float>& peaks, float top, float bottom) {
            if (peaks.empty())
            {
                return;
            }

            const float mid = (top + bottom) * 0.5f, half = (bottom - top) * 0.5f - 2.0f;
            const float step = b.width() / static_cast<float>(peaks.size());
            cnv.fill_style(mTheme.Accent().opacity(0.8f));

            for (std::size_t i = 0; i < peaks.size(); ++i)
            {
                const float px = b.left + step * static_cast<float>(i);
                const float a = std::max(0.5f, std::clamp(peaks[i], 0.0f, 1.0f) * half);
                cnv.fill_rect(el::rect{px, mid - a, px + std::max(1.0f, step - 0.4f), mid + a});
            }
        };
        const float split = b.top + b.height() * 0.5f;
        lane(mLeft, b.top + 3.0f, split - 1.0f);
        lane(mRight.empty() ? mLeft : mRight, split + 1.0f, b.bottom - 3.0f);

        const auto range = [&](double start, double end, bool active) {
            const float x0 = x(start), x1 = x(end);
            cnv.fill_style(active ? mTheme.Accent().opacity(0.20f) : mTheme.Text().opacity(0.10f));
            cnv.fill_rect(el::rect{x0, b.top, x1, b.bottom});

            // Outside a picked loop is shaded, so the part that plays stands out.
            if (active)
            {
                cnv.fill_style(el::rgba(0, 0, 0, 70));
                cnv.fill_rect(el::rect{b.left, b.top, x0, b.bottom});
                cnv.fill_rect(el::rect{x1, b.top, b.right, b.bottom});
            }

            const auto edge = active ? mTheme.Accent() : mTheme.Text().opacity(0.75f);

            for (const float ex : {x0, x1})
            {
                cnv.fill_style(edge);

                // With focus, the edge the keys move is marked.
                if (HasFocus() && ex == (mKeyEdge == 0 ? x0 : x1))
                {
                    cnv.fill_rect(el::rect{ex - 2.0f, b.bottom - 12.0f, ex + 2.0f, b.bottom});
                }

                if (active)
                {
                    cnv.fill_rect(el::rect{ex - 1.0f, b.top, ex + 1.0f, b.bottom});
                }
                else
                {
                    // Dashed while it is only a marked range.
                    for (float y = b.top; y < b.bottom; y += 8.0f)
                    {
                        cnv.fill_rect(el::rect{ex - 0.75f, y, ex + 0.75f, std::min(b.bottom, y + 4.0f)});
                    }
                }

                cnv.fill_round_rect(el::rect{ex - 4.0f, b.top, ex + 4.0f, b.top + 12.0f}, 2.0f);
            }
        };

        if (const auto* active = ActiveBand())
        {
            range(active->start, active->end, true);
        }
        else if (mCandidate)
        {
            range(mCandidate->first, mCandidate->second, false);
        }

        // Where Jump Back returns to, when a click set it.
        if (mMarker)
        {
            const float mx = std::round(x(*mMarker)) + 0.5f;
            cnv.fill_style(mTheme.Text().opacity(0.55f));

            for (float y = b.top + 2.0f; y < b.bottom; y += 6.0f)
            {
                cnv.fill_rect(el::rect{mx - 0.5f, y, mx + 0.5f, std::min(b.bottom, y + 3.0f)});
            }
        }

        const float px = std::round(x(mPlayhead)) + 0.5f;
        cnv.fill_style(mTheme.Ink());
        cnv.fill_rect(el::rect{px - 0.75f, b.top + 1.0f, px + 0.75f, b.bottom - 1.0f});
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state != el::mouse_button::left)
        {
            return false;
        }

        if (!HasAudio())
        {
            return true;
        }

        const double seconds = At(ctx, btn.pos);

        if (btn.down)
        {
            mAnchor = seconds;
            mAnchorX = btn.pos.x;
            mMode = Mode::Pending;

            // An edge of what can be edited, near enough, is taken by the press.
            if (const auto edit = Editable())
            {
                const float x0 = X(ctx, edit->first), x1 = X(ctx, edit->second);
                const float d0 = std::abs(btn.pos.x - x0), d1 = std::abs(btn.pos.x - x1);

                if (std::min(d0, d1) <= kHandleReach)
                {
                    mMode = Mode::Edge;
                    mEdge = d0 <= d1 ? 0 : 1;
                    mStart = edit->first;
                    mEnd = edit->second;
                }
            }

            return true;
        }

        const auto mode = mMode;
        mMode = Mode::None;

        switch (mode)
        {
        case Mode::Pending:

            if (onSeek)
            {
                onSeek(seconds);
            }

            break;
        case Mode::Sweep:
        case Mode::Edge:

            if (onRange)
            {
                onRange(mStart, mEnd, true);
            }

            break;
        default:
            break;
        }

        ctx.view.refresh(ctx);
        return true;
    }

    void drag(const el::context& ctx, el::mouse_button btn) override
    {
        if (!HasAudio())
        {
            return;
        }

        const double seconds = At(ctx, btn.pos);

        if (mMode == Mode::Pending && std::abs(btn.pos.x - mAnchorX) > 4.0f)
        {
            const auto* active = ActiveBand();

            if (active && mAnchor >= active->start && mAnchor <= active->end)
            {
                // A sweep inside the picked loop is not a request for a new one.
                mMode = Mode::Ignored;
            }
            else
            {
                if (active)
                {
                    for (auto& band : mBands)
                    {
                        band.active = false;
                    }

                    if (onSweepOutside)
                    {
                        onSweepOutside();
                    }
                }

                mMode = Mode::Sweep;
            }
        }

        if (mMode == Mode::Sweep)
        {
            mStart = std::min(mAnchor, seconds);
            mEnd = std::max(mAnchor, seconds);
            mCandidate = std::make_pair(mStart, mEnd);

            if (onRange)
            {
                onRange(mStart, mEnd, false);
            }
        }
        else if (mMode == Mode::Edge)
        {
            // An edge dragged past the other swaps with it.
            (mEdge == 0 ? mStart : mEnd) = seconds;

            if (mStart > mEnd)
            {
                std::swap(mStart, mEnd);
                mEdge = 1 - mEdge;
            }

            if (auto* active = ActiveBand())
            {
                active->start = mStart, active->end = mEnd;
            }
            else
            {
                mCandidate = std::make_pair(mStart, mEnd);
            }

            if (onRange)
            {
                onRange(mStart, mEnd, false);
            }
        }

        ctx.view.refresh(ctx);
    }

    bool wants_control() const override
    {
        return true;
    }

    // With focus, as the web's waveform (rangeSelect.ts): Left and Right move the picked loop's (or
    // the marked range's) selected edge by 0.05 s, 0.5 s with Shift; Up and Down pick the other
    // edge; Home and End take it to the track's ends.
    bool wants_focus() const override
    {
        return FocusWanted(HasAudio());
    }

    void begin_focus(focus_request) override
    {
        NoteFocus(true);
    }

    bool end_focus() override
    {
        NoteFocus(false);
        return true;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info;
        info.role = AccessRole::Slider;
        info.name = NameOr(Tr("practice.waveform"));
        info.value = mKeyEdge == 0 ? Tr("common.start") : Tr("common.end");
        return info;
    }

    bool key(const el::context& ctx, el::key_info k) override
    {
        if (k.action != el::key_action::press && k.action != el::key_action::repeat)
        {
            return false;
        }

        const auto edit = Editable();

        if (!HasAudio() || !edit)
        {
            return false;
        }

        double start = edit->first, end = edit->second;
        auto& edge = mKeyEdge == 0 ? start : end;

        switch (k.key)
        {
        case el::key_code::left:
        case el::key_code::right: {
            const double step = (k.modifiers & el::mod_shift) != 0 ? 0.5 : 0.05;
            edge = std::clamp(edge + (k.key == el::key_code::left ? -step : step), 0.0, mDuration);
            break;
        }
        case el::key_code::up:
        case el::key_code::down:
            mKeyEdge = 1 - mKeyEdge;
            ctx.view.refresh(ctx);
            return true;
        case el::key_code::home:
            edge = 0.0;
            break;
        case el::key_code::end:
            edge = mDuration;
            break;
        default:
            return false;
        }

        if (start > end)
        {
            std::swap(start, end);
            mKeyEdge = 1 - mKeyEdge;
        }

        if (auto* active = ActiveBand())
        {
            active->start = start, active->end = end;
        }
        else
        {
            mCandidate = std::make_pair(start, end);
        }

        if (onRange)
        {
            onRange(start, end, true);
        }

        ctx.view.refresh(ctx);
        return true;
    }

  private:
    enum class Mode
    {
        None,
        Pending, // pressed, not moved yet: a seek on release
        Sweep,   // marking a range for a new loop
        Edge,    // moving an edge of the picked loop or the marked range
        Ignored, // a sweep inside the picked loop
    };

    [[nodiscard]] bool HasAudio() const
    {
        return mDuration > 0.0 && !mLeft.empty();
    }

    [[nodiscard]] Band* ActiveBand()
    {
        const auto it = std::find_if(mBands.begin(), mBands.end(), [](const Band& band) { return band.active; });
        return it != mBands.end() ? &*it : nullptr;
    }

    [[nodiscard]] std::optional<std::pair<double, double>> Editable()
    {
        if (const auto* active = ActiveBand())
        {
            return std::make_pair(active->start, active->end);
        }

        return mCandidate;
    }

    [[nodiscard]] double At(const el::context& ctx, el::point p) const
    {
        return std::clamp(static_cast<double>((p.x - ctx.bounds.left) / std::max(1.0f, ctx.bounds.width())), 0.0, 1.0) *
               mDuration;
    }

    [[nodiscard]] float X(const el::context& ctx, double seconds) const
    {
        return ctx.bounds.left + static_cast<float>(std::clamp(seconds / mDuration, 0.0, 1.0)) * ctx.bounds.width();
    }

    const Theme& mTheme;
    std::vector<float> mLeft, mRight;
    double mDuration = 0.0;
    std::vector<Band> mBands;
    std::optional<std::pair<double, double>> mCandidate;
    double mPlayhead = 0.0;
    std::optional<double> mMarker;
    bool mDragOver = false;
    Mode mMode = Mode::None;
    int mEdge = 0;
    int mKeyEdge = 0; // the edge the keys move: 0 the start, 1 the end
    double mAnchor = 0.0, mStart = 0.0, mEnd = 0.0;
    float mAnchorX = 0.0f;
};

/// What the waveform shows over the track, as its binding compares it each tick: the playhead is
/// cut to 1/2000 of the track, so the wave is redrawn only when something on it moves a pixel.
struct WaveShown
{
    double head = 0.0;
    std::vector<PracticeWave::Band> bands;
    std::optional<std::pair<double, double>> candidate;
    std::optional<double> marker;
    bool operator==(const WaveShown&) const = default;
};

struct StemWaveShown
{
    double head = 0.0;
    double loopStart = 0.0;
    double loopEnd = 0.0;
    bool hasLoop = false;
    bool operator==(const StemWaveShown&) const = default;
};

el::color AmberInk(const Theme& theme)
{
    return theme.Pick(el::rgba(255, 204, 102, 245), el::rgba(138, 90, 0, 255));
}

el::color AmberTint(const Theme& theme)
{
    return theme.Pick(el::rgba(255, 204, 102, 26), el::rgba(224, 160, 32, 42));
}

el::color ErrorInk(const Theme& theme)
{
    return theme.Pick(el::rgba(240, 128, 136, 255), el::rgba(185, 38, 46, 255));
}

el::color StemAccentColour(const Theme& theme, const std::string& id)
{
    if (id == "guitar")
    {
        return theme.Pick(el::rgba(240, 173, 78, 255), el::rgba(184, 114, 0, 255));
    }

    if (id == "drums")
    {
        return theme.Pick(el::rgba(224, 108, 117, 255), el::rgba(194, 52, 64, 255));
    }

    if (id == "bass")
    {
        return theme.Pick(el::rgba(79, 142, 247, 255), el::rgba(36, 98, 204, 255));
    }

    if (id == "vocals")
    {
        return theme.Pick(el::rgba(184, 122, 255, 255), el::rgba(126, 68, 201, 255));
    }

    if (id == "piano")
    {
        return theme.Pick(el::rgba(61, 201, 176, 255), el::rgba(24, 138, 118, 255));
    }

    return theme.Pick(el::rgba(138, 148, 166, 255), el::rgba(92, 102, 118, 255));
}

/// Clickable per-stem waveform lane with a colour-coded left accent, active loop tint, and
/// live playhead indicator (mirrors .practice-tool-stem-wave in the web UI).
class StemWave final : public el::element, public Drawn, public TapTarget
{
  public:
    StemWave(const Theme& theme, el::color accent, std::vector<float> peaks, double duration, bool silenced)
        : mTheme(theme), mAccent(accent), mPeaks(std::move(peaks)), mDuration(duration), mSilenced(silenced)
    {
    }

    void Update(const StemWaveShown& shown)
    {
        mShown = shown;
    }

    std::function<void(double seconds)> onSeek;

    bool wants_control() const override
    {
        return true;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{120.0f, kStemWaveHeight}, {el::full_extent, kStemWaveHeight}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        cnv.fill_style(mTheme.Pick(el::rgba(0, 0, 0, 72), el::rgba(0, 0, 0, 16)));
        cnv.fill_round_rect(b, 5.0f);
        cnv.stroke_style(mTheme.Border().opacity(0.65f));
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 5.0f);

        // Colour-coded stem accent stripe on the left edge.
        cnv.fill_style(mSilenced ? mAccent.opacity(0.35f) : mAccent);
        cnv.fill_round_rect(el::rect{b.left, b.top, b.left + 3.0f, b.bottom}, 2.0f);

        if (mDuration <= 0.0)
        {
            return;
        }

        const auto xAt = [&](double sec) {
            return b.left + static_cast<float>(std::clamp(sec / mDuration, 0.0, 1.0)) * b.width();
        };

        if (mShown.hasLoop)
        {
            const float x0 = xAt(mShown.loopStart);
            const float x1 = xAt(mShown.loopEnd);
            cnv.fill_style(mTheme.Pick(el::rgba(255, 204, 102, 38), el::rgba(255, 204, 102, 54)));
            cnv.fill_rect(el::rect{x0, b.top + 1.0f, x1, b.bottom - 1.0f});
        }

        if (!mPeaks.empty())
        {
            const float mid = (b.top + b.bottom) * 0.5f;
            const float half = std::max(2.0f, (b.height() - 6.0f) * 0.5f);
            const float step = b.width() / static_cast<float>(mPeaks.size());
            cnv.fill_style(mSilenced ? mAccent.opacity(0.25f)
                                     : mTheme.Pick(mAccent.opacity(0.72f), mAccent.opacity(0.65f)));

            for (std::size_t i = 0; i < mPeaks.size(); ++i)
            {
                const float px = b.left + static_cast<float>(i) * step;
                const float amp = std::max(0.5f, std::clamp(mPeaks[i], 0.0f, 1.0f) * half);
                cnv.fill_rect(el::rect{px, mid - amp, px + std::max(1.0f, step - 0.4f), mid + amp});
            }
        }

        const float px = std::round(xAt(mShown.head)) + 0.5f;
        cnv.fill_style(mTheme.Pick(el::rgba(255, 255, 255, 230), el::rgba(20, 26, 38, 220)));
        cnv.fill_rect(el::rect{px - 0.75f, b.top + 1.0f, px + 0.75f, b.bottom - 1.0f});
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state != el::mouse_button::left || mDuration <= 0.0 || !onSeek)
        {
            return false;
        }

        if (btn.down)
        {
            mDown = true;
            return true;
        }

        const bool wasDown = mDown;
        mDown = false;

        if (!wasDown || ReleasedAway(btn) || !ctx.bounds.includes(btn.pos))
        {
            return false;
        }

        const double ratio = std::clamp(
            static_cast<double>((btn.pos.x - ctx.bounds.left) / std::max(1.0f, ctx.bounds.width())), 0.0, 1.0);
        onSeek(ratio * mDuration);
        return true;
    }

  private:
    const Theme& mTheme;
    el::color mAccent;
    std::vector<float> mPeaks;
    double mDuration = 0.0;
    bool mSilenced = false;
    bool mDown = false;
    StemWaveShown mShown;
};

/// Mini song-position rail along the bottom of a loop row (mirrors .practice-tool-loop-timeline).
class LoopTimelineBar final : public el::element
{
  public:
    LoopTimelineBar(const Theme& theme, double startRatio, double endRatio, bool active)
        : mTheme(theme), mStart(std::clamp(startRatio, 0.0, 1.0)), mEnd(std::clamp(endRatio, 0.0, 1.0)), mActive(active)
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{40.0f, 3.0f}, {el::full_extent, 3.0f}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        cnv.fill_style(mTheme.Border().opacity(0.55f));
        cnv.fill_round_rect(b, 1.5f);
        const float x0 = b.left + static_cast<float>(mStart) * b.width();
        const float x1 = std::max(x0 + 4.0f, b.left + static_cast<float>(mEnd) * b.width());
        cnv.fill_style(mActive ? AmberInk(mTheme) : mTheme.Accent().opacity(0.75f));
        cnv.fill_round_rect(el::rect{x0, b.top, std::min(b.right, x1), b.bottom}, 1.5f);
    }

  private:
    const Theme& mTheme;
    double mStart = 0.0, mEnd = 0.0;
    bool mActive = false;
};

std::string DetectActiveStemPreset(const std::vector<guitarfx::uiclient::PracticeToolStemChannel>& stems)
{
    if (stems.empty())
    {
        return {};
    }

    bool anySolo = false;
    bool allUnmuted = true;
    bool allUnity = true;
    bool guitarMuted = false;
    bool guitarSolo = false;
    bool onlyGuitarSolo = true;
    bool onlyGuitarMuted = true;
    bool rhythmOnly = true;

    for (const auto& s : stems)
    {
        if (s.solo)
        {
            anySolo = true;
        }

        if (s.muted)
        {
            allUnmuted = false;
        }

        if (std::abs(s.gain - 1.0) >= 0.02)
        {
            allUnity = false;
        }

        if (s.id == "guitar")
        {
            guitarMuted = s.muted;
            guitarSolo = s.solo;
        }
        else
        {
            if (s.solo)
            {
                onlyGuitarSolo = false;
            }

            if (s.muted)
            {
                onlyGuitarMuted = false;
            }
        }

        if (s.id == "drums" || s.id == "bass")
        {
            if (s.muted)
            {
                rhythmOnly = false;
            }
        }
        else if (!s.muted)
        {
            rhythmOnly = false;
        }
    }

    if (!anySolo && allUnmuted && allUnity)
    {
        return "full";
    }

    if (guitarSolo && onlyGuitarSolo)
    {
        return "guitar-only";
    }

    if (!anySolo && guitarMuted && onlyGuitarMuted)
    {
        return "no-guitar";
    }

    if (!anySolo && rhythmOnly)
    {
        return "rhythm";
    }

    return {};
}

Ptr Heading(const Theme& theme, const std::string& text)
{
    auto t = std::make_shared<Text>(theme, Upper(text), 9.5f, Weight::SemiBold);
    t->AccessHeading(2); // a section title, to a screen reader
    t->Colour(theme.TextSecondary());
    return t;
}

std::string LoopRange(const practice::Loop& loop)
{
    return practice::FormatClock(loop.startSec) + "\xE2\x80\x93" + practice::FormatClock(loop.endSec);
}
} // namespace

std::string Shell::PracticeToolSignature() const
{
    if (!mPractice)
    {
        return {};
    }

    const auto& t = mPractice->Track();
    const auto& f = mPractice->Faders();
    const bool mixActive =
        std::abs(f.gain - 1.0) > 0.005 || std::abs(f.balance) > 0.005 || practice::IsEqShaping(mPractice->GetEq());
    std::string s =
        t.filePath + "|" + std::to_string(t.loads) + "|tab" + std::to_string(static_cast<int>(mPracticeSubTab)) +
        (t.playing ? "|p" : "|") + (mPractice->Candidate() ? "c" : "") + (mixActive ? "m" : "") + "|" +
        std::to_string(static_cast<int>(std::llround(f.speed * 100.0))) + "|" + mPractice->SelectedProjectId() + "|e" +
        mPracticeEditingLoop + (mPracticeIncludePreset ? "|i" : "|") + mState.activePresetId;

    for (const auto& loop : mPractice->Loops())
    {
        s += "|" + loop.id + ":" + loop.name + ":" + LoopRange(loop);

        if (loop.settings)
        {
            s += ":" + std::to_string(static_cast<int>(std::llround(loop.settings->speed * 100.0))) + ":" +
                 std::to_string(static_cast<int>(std::llround(loop.settings->pitchSemitones * 10.0)));
        }
    }

    if (const auto* active = mPractice->ActiveLoop())
    {
        s += "|a" + active->id;
    }

    if (const auto& deleted = mPractice->DeletedLoop())
    {
        s += "|d" + deleted->id;
    }

    for (const auto& project : mPractice->Projects())
    {
        s += "|P" + project.id + ":" + project.name;

        for (const auto& link : project.links)
        {
            s += "," + link.id;
        }
    }

    const bool stemsFeature = guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::PracticeStems);
    s += stemsFeature ? "|SF1" : "|SF0";

    if (stemsFeature)
    {
        const auto& st = t.stems;
        const auto& sm = t.smartMetronome;
        s += "|st:" + st.status + ":" + std::to_string(static_cast<int>(st.progress * 100.0)) + ":" +
             (st.cachedAvailable ? "1" : "0") + (st.modelDownloaded ? "1" : "0") + ":" + st.error;

        bool allDefaultGain = !st.stems.empty();

        for (const auto& ch : st.stems)
        {
            s += "," + ch.id + (ch.muted ? "m" : "") + (ch.solo ? "s" : "") + (ch.waveformPeaks.empty() ? "" : "w");

            if (std::abs(ch.gain - 1.0) > 0.01)
            {
                allDefaultGain = false;
            }
        }

        s += allDefaultGain ? ":dg1" : ":dg0";

        s += "|sm:" + std::to_string(sm.enabled ? 1 : 0) + ":" + std::to_string(sm.valid ? 1 : 0) + ":" +
             std::to_string(static_cast<int>(std::llround(sm.bpm * 10.0))) + ":" +
             std::to_string(static_cast<int>(std::llround(sm.effectiveBpm * 10.0))) + ":" +
             std::to_string(sm.timeSigNum) + "/" + std::to_string(sm.timeSigDen) + (sm.fromDrums ? "d" : "");
    }

    s += PracticeTabAvailable() ? "|TA1" : "|TA0";
    s += "|tb:" + std::to_string(t.tab.generation) + (mPracticeTabClosed ? "c" : "") + ":" +
         std::to_string(mPracticeTabTracks.size()) + ":" + std::to_string(mPracticeTabTrackIdx) + ":" +
         mPracticeTabStaves + ":" + t.tab.error;

    return s;
}

Ptr Shell::BuildPracticeTool(float width)
{
    auto& tool = *mPractice;
    tool.TryAutoLoadLastProject();
    const auto& track = tool.Track();
    const bool hasAudio = tool.HasAudio();
    const auto position = [this] { return mPractice->PositionNow(guitarfx::uiclient::LooperClockNow()); };
    std::vector<Ptr> body;
    const auto field = [this](std::shared_ptr<el::basic_input_box>& box, Ptr& element, const char* placeholder) {
        if (!box)
        {
            auto [e, b] = el::input_box(placeholder, Font(Weight::Regular), 1.0f);
            box = b;
            element = el::share(std::move(e));
        }

        return Rounded(mTheme.Tertiary(), 6.0f, Pad(8, 0, 8, 0, element));
    };
    const auto hintText = [this](const std::string& text, float size = 11.0f) {
        auto t = std::make_shared<Text>(mTheme, text, size);
        t->Colour(mTheme.TextSecondary());
        return t;
    };

    // ── The project bar, as the web's: the saved projects, Delete, the name, Preset and Save ──
    const auto projects = tool.Projects();
    const auto selected = std::find_if(projects.begin(), projects.end(), [&tool](const practice::Project& p) {
        return p.id == tool.SelectedProjectId();
    });
    auto title = std::make_shared<Text>(mTheme, Tr("common.practiceTool"), 15.0f, Weight::SemiBold);
    title->Colour(mTheme.Text());
    auto projectButton = std::make_shared<PickerField>(mTheme, mIcons);
    projectButton->Set(selected != projects.end() ? selected->name
                       : projects.empty()         ? std::string(Tr("jam.noSavedProjects"))
                                                  : std::string(Tr("common.savedProjects")));
    projectButton->AccessName(Tr("common.savedProjects"));
    projectButton->Enabled(!projects.empty());
    projectButton->onClick = [this, b = projectButton.get()] { OpenPracticeProjects(b->Bounds()); };
    auto remove = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    remove->Size(64, 30).Label(Tr("common.delete"), 11.0f).Disabled(selected == projects.end());
    remove->Tooltip(Tr("jam.deleteTheSelectedProject"));
    remove->onClick = [this] { DeletePracticeProject(); };

    // The name follows the project picked, and keeps what is typed while the section rebuilds.
    auto nameField = field(mPracticeNameBox, mPracticeNameField, Tr("common.projectName"));
    const std::string shownFor = selected != projects.end() ? selected->id : std::string();

    if (mPracticeNameFor != shownFor && !mPracticeNameBox->is_focus())
    {
        mPracticeNameFor = shownFor;
        mPracticeNameBox->set_text(selected != projects.end() ? selected->name : std::string());
    }

    mPracticeNameBox->on_enter = [this](std::string_view) {
        SavePracticeProject();
        return true;
    };
    auto withPreset = std::make_shared<CheckBox>(mTheme, Tr("common.preset"), 11.5f);
    withPreset->Set(mPracticeIncludePreset && !mState.activePresetId.empty());
    withPreset->Enabled(!mState.activePresetId.empty());
    withPreset->Tooltip(Tr("jam.alsoSaveTheCurrentlySelected"));
    withPreset->onClick = [this] {
        mPracticeIncludePreset = !mPracticeIncludePreset;
        Mark(kPage);
    };
    auto save = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    save->Size(64, 30).Label(Tr("common.save"), 11.0f);
    // Save waits for a track and a name, as the web's.
    mLive.Bind(
        save,
        [this, box = std::weak_ptr<el::basic_input_box>(mPracticeNameBox)] {
            const auto b = box.lock();
            const auto text = b ? b->get_utf8() : std::string();
            return mPractice->HasAudio() && text.find_first_not_of(" \t") != std::string::npos;
        },
        [](IconButton& b, bool ready) { b.Disabled(!ready); });
    save->onClick = [this] { SavePracticeProject(); };
    const float nameWidth = std::clamp(width - 520.0f, 140.0f, 260.0f);
    std::vector<Ptr> bar{FixedWidth(200, projectButton),
                         HGap(6),
                         remove,
                         HGap(12),
                         FixedWidth(nameWidth, FixedHeight(30, nameField)),
                         HGap(8),
                         Middle(withPreset),
                         HGap(8),
                         save};

    if (width >= 820.0f)
    {
        body.push_back(FixedHeight(30, Row({Middle(title), Stretch(), Row(bar)})));
    }
    else
    {
        body.push_back(FixedHeight(24, title));
        body.push_back(VGap(6));
        body.push_back(FixedHeight(30, Row({Row(bar), Stretch()})));
    }

    // The hint under the bar (projectsPanel.ts buildHintText).
    std::string hint;

    if (selected != projects.end())
    {
        const auto& p = *selected;
        hint = Tr("practice.loops", {{"fileTitle", p.fileTitle}, {"count", p.loops.size()}});

        if (!p.youtubeVideoId.empty() && p.filePath.empty())
        {
            hint = Tr("practice.youtube", {{"videoId", (p.youtubeTitle.empty() ? p.youtubeVideoId : p.youtubeTitle)}});
        }

        if (p.kept.contains("tab") && p.kept["tab"].is_object())
        {
            hint += Tr("practice.tab2", {{"kept", p.kept["tab"].value("fileName", std::string("tab"))}});
        }

        if (!p.presetName.empty())
        {
            hint += Tr("practice.preset2", {{"presetName", p.presetName}});
        }
        else if (!p.presetId.empty())
        {
            hint += " \xC2\xB7 a saved preset";
        }
    }
    else if (projects.empty())
    {
        hint = hasAudio ? Tr("practice.saveTheLoadedTrackIts") : Tr("practice.loadATrackToSave");
    }
    else
    {
        hint = Tr("practice.pickASavedProjectTo");
    }

    body.push_back(VGap(6));
    body.push_back(FixedHeight(18, hintText(hint)));
    body.push_back(VGap(10));

    // ── The waveform, with the file, + Add Loop and Browse over its top corners ──
    auto wave = std::make_shared<PracticeWave>(mTheme);
    wave->Track(track.peaksL, track.peaksR, track.durationSec);
    wave->AccessName(Tr("practice.waveform"));
    wave->onSeek = [this](double seconds) { mPractice->ClickAt(seconds); };
    wave->onSweepOutside = [this] { mPractice->ReleaseActiveLoop(); };
    wave->onRange = [this](double start, double end, bool done) { mPractice->SetRange(start, end, done); };
    mLive.Bind(
        wave,
        [this, position, step = std::max(1.0, track.durationSec) / 2000.0] {
            WaveShown shown{
                std::floor(position() / step) * step, {}, mPractice->Candidate(), mPractice->JumpBackMarker()};
            const auto* active = mPractice->ActiveLoop();

            for (const auto& loop : mPractice->Loops())
            {
                shown.bands.push_back({loop.startSec, loop.endSec, active && active->id == loop.id});
            }

            return shown;
        },
        [](PracticeWave& w, const WaveShown& shown) {
            w.Ranges(shown.bands, shown.candidate);
            w.Playhead(shown.head);
            w.Marker(shown.marker);
        });
    mLive.Bind(wave, [this] { return mPracticeDragOver; }, [](PracticeWave& w, bool over) { w.DragOver(over); });

    auto fileBadge = std::make_shared<Text>(mTheme, hasAudio ? track.title : std::string(Tr("jam.noFileLoaded")), 11.0f,
                                            Weight::Medium);
    fileBadge->Colour(hasAudio ? mTheme.Text() : mTheme.TextSecondary());

    auto browse = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    browse->Size(104, 26).Label(Tr("common.browseFile"), 11.0f);
    browse->onClick = [this] {
        // A new track resets the faders: ask first when one is loaded.
        if (!mPractice->HasAudio())
        {
            mPractice->Browse();
            return;
        }

        OpenConfirm(Tr("practice.loadANewFile"), Tr("practice.volumeBalanceSpeedAndPitch"), Tr("practice.loadNewFile"),
                    [this] { mPractice->Browse(); });
    };
    std::vector<Ptr> overlay{
        Rounded(mTheme.Pick(el::rgba(10, 14, 24, 165), el::rgba(255, 255, 255, 225)), 11.0f,
                Pad(8, 3, 8, 3, FixedWidth(std::min(360.0f, width * 0.45f), FixedHeight(18, fileBadge)))),
        Stretch()};

    if (hasAudio && tool.Candidate() && !tool.ActiveLoop())
    {
        auto add = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Accent);
        add->Size(90, 26).Label(Tr("common.addLoop"), 11.0f);
        add->onClick = [this] {
            const auto id = mPractice->AddLoop();

            if (!id.empty())
            {
                EditPracticeLoop(id, true);
            }
        };
        overlay.push_back(add);
        overlay.push_back(HGap(6));
    }

    overlay.push_back(browse);
    body.push_back(
        FixedHeight(kWaveHeight, Over(Col({Pad(10, 8, 8, 0, FixedHeight(26, Row(overlay))), VGap(0)}), wave)));
    body.push_back(VGap(10));

    // ── Unified Transport & Quick Practice Bar (matches web UI's .practice-tool-transport-bar) ──
    {
        auto playHero = std::make_shared<metronome::RoundButton>(mTheme, mIcons, 38.0f, "");
        playHero->Icon(track.playing ? "ui-pause" : "ui-play");
        playHero->Enabled(hasAudio);
        playHero->AccessName(track.playing ? Tr("common.pause") : Tr("common.play"));
        playHero->onClick = [this] { mPractice->PlayPause(); };

        auto stopBtn = std::make_shared<IconButton>(mTheme, mIcons, "ui-stop", IconButton::Look::Boxed);
        stopBtn->Size(30, 30).IconSize(12).Disabled(!hasAudio);
        stopBtn->AccessName(Tr("common.stop"));
        stopBtn->Tooltip(Tr("common.stop"));
        stopBtn->onClick = [this] { mPractice->Stop(); };

        auto jumpBtn = std::make_shared<IconButton>(mTheme, mIcons, "ui-jump-back", IconButton::Look::Boxed);
        jumpBtn->Size(30, 30).IconSize(12).Disabled(!hasAudio);
        jumpBtn->AccessName(Tr("common.jumpBack"));
        jumpBtn->Tooltip(Tr("practice.jumpBackToLoopStart"));
        jumpBtn->onClick = [this] { mPractice->JumpBack(); };

        auto clock = std::make_shared<Text>(
            mTheme, hasAudio ? ("0:00 / " + practice::FormatClock(track.durationSec)) : std::string("0:00 / 0:00"),
            12.0f, Weight::SemiBold);
        clock->Colour(hasAudio ? mTheme.Ink() : mTheme.TextMuted()).Fixed(true);

        if (hasAudio)
        {
            mLive.Bind(
                clock, [position] { return static_cast<long>(std::floor(position())); },
                [total = practice::FormatClock(track.durationSec)](Text& t, long seconds) {
                    t.Set(practice::FormatClock(static_cast<double>(seconds)) + " / " + total);
                });
        }

        const auto& faders = tool.Faders();
        const bool mixActive = std::abs(faders.gain - 1.0) > 0.005 || std::abs(faders.balance) > 0.005 ||
                               practice::IsEqShaping(tool.GetEq());
        auto mixBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        mixBtn->Size(68, 30).Label(mixActive ? Tr("practice.mix") : Tr("common.mix"), 11.0f).Lit(mixActive);
        mixBtn->Tooltip(Tr("jam.backingTrackVolumeBalanceAnd"));

        if (mixActive)
        {
            mixBtn->Ink(mTheme.Accent());
        }

        mixBtn->onClick = [this] { OpenPracticeMix(); };

        std::vector<Ptr> transport{playHero,        HGap(8),  Middle(stopBtn), HGap(6),
                                   Middle(jumpBtn), HGap(12), Middle(clock)};

        if (const auto* active = tool.ActiveLoop(); active && hasAudio)
        {
            const auto amber = AmberInk(mTheme);
            auto status = std::make_shared<Text>(mTheme, Tr("practice.looping", {{"name", active->name}}), 11.0f,
                                                 Weight::SemiBold);
            status->Colour(amber).Fixed(true);
            auto clearLoop = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
            clearLoop->Size(20, 20).Label("\xE2\x9C\x95", 10.0f).Ink(amber);
            clearLoop->AccessName(Tr("jam.exitActiveLoop"));
            clearLoop->Tooltip(Tr("practice.stopLoopingThisSection"));
            clearLoop->onClick = [this] { mPractice->ReleaseActiveLoop(); };
            auto pill =
                Rounded(AmberTint(mTheme), 12.0f, Pad(8, 3, 4, 3, Row({Middle(status), HGap(4), Middle(clearLoop)})));
            transport.push_back(HGap(10));
            transport.push_back(Middle(pill));
        }

        transport.push_back(Stretch());
        transport.push_back(Middle(mixBtn));
        body.push_back(FixedHeight(38, Row(transport)));
        body.push_back(VGap(8));

        // Quick Speed (+ presets) & Pitch row: keeps the two everyday practice controls handy
        // while Volume, Balance & EQ stay tucked inside Mix.
        auto makeCompactFader = [this](Fader fader) {
            const auto& spec = practice::SpecFor(fader);
            auto slider = std::make_shared<ParamSlider>(mTheme, TrText(spec.label));
            mLive.Bind(
                slider, [this, fader] { return practice::FaderValue(mPractice->Faders(), fader); },
                [fader](ParamSlider& s, double value) {
                    s.Update(practice::FaderToSlider(fader, value), practice::FormatFader(fader, value));
                });
            slider->onChange = [this, fader, s = slider.get()](double position) {
                const double v = practice::SliderToFader(fader, position);
                mPractice->SetFader(fader, v, false);
                s->Update(position, practice::FormatFader(fader, v));
            };
            slider->onRelease = [this, fader] {
                mPractice->SetFader(fader, practice::FaderValue(mPractice->Faders(), fader), true);
            };
            slider->onReset = [this, fader] { mPractice->SetFader(fader, practice::SpecFor(fader).def, true); };
            slider->onEditValue = [this, fader] {
                const auto& spec = practice::SpecFor(fader);
                OpenPrompt(TrText(spec.label),
                           practice::FormatFader(fader, practice::FaderValue(mPractice->Faders(), fader)),
                           Tr("common.set"), {.placeholder = practice::FormatFader(fader, spec.def)},
                           [this, fader](const std::string& text) {
                               if (const auto value = practice::ParseFader(fader, text))
                               {
                                   mPractice->SetFader(fader, *value, true);
                               }
                               else
                               {
                                   ShowToast(Tr("practice.valueNotSet"),
                                             Tr("practice.isNotAValueIt", {{"value", text}}), true);
                               }
                           });
            };
            return slider;
        };

        auto speedSlider = makeCompactFader(Fader::Speed);
        auto pitchSlider = makeCompactFader(Fader::Pitch);

        std::vector<Ptr> speedChips;

        for (const auto& [val, lbl] :
             std::array<std::pair<double, const char*>, 4>{{{0.5, "50%"}, {0.75, "75%"}, {0.85, "85%"}, {1.0, "100%"}}})
        {
            const bool isActive = std::abs(faders.speed - val) < 0.005;
            auto chip = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            chip->Size(42, 24).Label(lbl, 10.0f).Lit(isActive);

            if (isActive)
            {
                chip->Ink(mTheme.Accent());
            }

            chip->onClick = [this, val] { mPractice->SetFader(Fader::Speed, val, true); };

            if (!speedChips.empty())
            {
                speedChips.push_back(HGap(4));
            }

            speedChips.push_back(chip);
        }

        if (width >= 760.0f)
        {
            body.push_back(FixedHeight(
                34, Row({Stretch(speedSlider), HGap(8), Middle(Row(speedChips)), HGap(16), Stretch(pitchSlider)})));
        }
        else
        {
            body.push_back(FixedHeight(34, Row({Stretch(speedSlider), HGap(8), Middle(Row(speedChips))})));
            body.push_back(VGap(4));
            body.push_back(FixedHeight(34, pitchSlider));
        }

        body.push_back(VGap(12));
    }

    // ── Supporting Workspace Tab Bar: Loops (default) | Tablature (when WebView available) | Stems & Beat | Links ──
    const bool tabAvailable = PracticeTabAvailable();
    const bool stemsFeature = guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::PracticeStems);

    if (!tabAvailable && mPracticeSubTab == PracticeSubTab::Tab)
    {
        mPracticeSubTab = PracticeSubTab::Loops;
    }

    if (!stemsFeature && mPracticeSubTab == PracticeSubTab::Stems)
    {
        mPracticeSubTab = PracticeSubTab::Loops;
    }

    if (track.tab.generation != mPracticeTabLoadedGen && !track.tab.dataBase64.empty())
    {
        mPracticeTabClosed = false;
    }

    const bool hasTab = !mPracticeTabClosed && !track.tab.dataBase64.empty();

    {
        const auto makeTab = [this](PracticeSubTab tab, const std::string& label, float minW) {
            const bool isActive = mPracticeSubTab == tab;
            auto b = std::make_shared<IconButton>(mTheme, mIcons, "",
                                                  isActive ? IconButton::Look::Accent : IconButton::Look::Boxed);
            b->Size(minW, 28).Label(label, 11.5f);
            b->onClick = [this, tab] {
                if (mPracticeSubTab != tab)
                {
                    mPracticeSubTab = tab;
                    Mark(kPage);
                }
            };
            return b;
        };

        const std::size_t loopCount = tool.Loops().size();
        const std::size_t linkCount = selected != projects.end() ? selected->links.size() : 0;
        const std::string loopsLabel =
            loopCount > 0 ? (Tr("practice.loops2", {{"loopCount", loopCount}})) : Tr("common.loops");
        const std::string tabLabel = hasTab ? Tr("practice.tablature") : Tr("common.tablature");
        const std::string linksLabel =
            linkCount > 0 ? (Tr("practice.links", {{"linkCount", linkCount}})) : Tr("common.links");
        const bool stemsDot = stemsFeature && (track.stems.status == "ready" || track.stems.status == "separating" ||
                                               track.stems.status == "downloading" || track.smartMetronome.enabled);
        const std::string stemsLabel = stemsDot ? Tr("practice.stemsBeat") : Tr("common.stemsBeat");

        std::vector<Ptr> tabs{makeTab(PracticeSubTab::Loops, loopsLabel, loopCount > 0 ? 96.0f : 76.0f)};

        if (tabAvailable)
        {
            tabs.push_back(HGap(6));
            tabs.push_back(makeTab(PracticeSubTab::Tab, tabLabel, hasTab ? 106.0f : 92.0f));
        }

        if (stemsFeature)
        {
            tabs.push_back(HGap(6));
            tabs.push_back(makeTab(PracticeSubTab::Stems, stemsLabel, stemsDot ? 124.0f : 112.0f));
        }

        tabs.push_back(HGap(6));
        tabs.push_back(makeTab(PracticeSubTab::Links, linksLabel, linkCount > 0 ? 92.0f : 72.0f));
        tabs.push_back(Stretch());

        body.push_back(FixedHeight(28, Row(tabs)));
        body.push_back(VGap(10));
    }

    // ── Active Tab Panel ──
    if (mPracticeSubTab == PracticeSubTab::Loops)
    {
        std::vector<Ptr> loops;
        auto newLoop = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        newLoop->Size(92, 26).Label(Tr("common.newLoop"), 11.0f).Disabled(!hasAudio);
        newLoop->onClick = [this] {
            const auto id = mPractice->AddLoop();

            if (!id.empty())
            {
                EditPracticeLoop(id, true);
            }
        };
        loops.push_back(
            FixedHeight(26, Row({Middle(hintText(Tr("jam.dragOnTheWaveformTo"), 11.0f)), Stretch(), newLoop})));
        loops.push_back(VGap(8));

        if (const auto& deleted = tool.DeletedLoop())
        {
            auto text = std::make_shared<Text>(mTheme, Tr("practice.deleted", {{"name", deleted->name}}), 11.0f);
            text->Colour(mTheme.TextSecondary());
            auto undo = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            undo->Size(56, 22).Label(Tr("common.undo"), 10.5f);
            undo->onClick = [this] { mPractice->UndoDelete(); };
            loops.push_back(
                FixedHeight(28, Rounded(mTheme.Text().opacity(0.05f), 6.0f, Pad(8, 3, 4, 3, Row({text, undo})))));
            loops.push_back(VGap(6));
        }

        if (tool.Loops().empty())
        {
            loops.push_back(FixedHeight(36, Rounded(mTheme.Text().opacity(0.04f), 8.0f,
                                                    Pad(12, 8, 12, 8,
                                                        hintText(hasAudio ? Tr("practice.noLoopsSavedForThisTrack")
                                                                          : Tr("practice.loadATrackToMark"),
                                                                 11.0f)))));
        }

        const double dur = std::max(0.001, track.durationSec);

        for (const auto& loop : tool.Loops())
        {
            const bool active = tool.ActiveLoop() && tool.ActiveLoop()->id == loop.id;
            const bool playingThis = active && track.playing;
            const bool editing = loop.id == mPracticeEditingLoop;
            const auto id = loop.id;

            auto pick = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
            pick->Size(22, 24).Label(active ? "\xE2\x97\x8F" : "\xE2\x97\x8B", 11.0f);
            pick->Tooltip(active ? Tr("practice.activeLoopClickToDeactivate") : Tr("practice.selectLoop"));

            if (active)
            {
                pick->Ink(AmberInk(mTheme));
            }

            pick->onClick = [this, id] { mPractice->SelectLoop(id); };

            auto playLoop = std::make_shared<IconButton>(mTheme, mIcons, playingThis ? "ui-stop" : "ui-play",
                                                         IconButton::Look::Ghost);
            playLoop->Size(24, 24).IconSize(10);

            if (playingThis)
            {
                playLoop->Ink(AmberInk(mTheme));
            }

            playLoop->onClick = [this, id] { mPractice->ToggleLoopPlayback(id); };

            auto erase = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
            erase->Size(24, 24).Label("\xE2\x9C\x95", 10.5f);
            erase->AccessName(Tr("common.deleteLoop"));
            erase->Tooltip(Tr("common.delete"));
            erase->onClick = [this, id] {
                if (mPracticeEditingLoop == id)
                {
                    mPracticeEditingLoop.clear();
                }

                mPractice->DeleteLoop(id);
            };

            Ptr row;

            if (editing)
            {
                auto names = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
                names->Size(22, 26).Caret(true);
                names->AccessName(Tr("practice.songSections"));
                names->onClick = [this, n = names.get()] { OpenPracticeLoopNames(n->Bounds()); };
                auto keep = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Accent);
                keep->Size(48, 24).Label(Tr("common.done"), 10.5f);
                keep->onClick = [this] { CommitPracticeLoopEdit(true); };
                auto dash = std::make_shared<Text>(mTheme, "\xE2\x80\x93", 11.0f);
                dash->Colour(mTheme.TextSecondary());
                auto unit = std::make_shared<Text>(mTheme, "s", 11.0f);
                unit->Colour(mTheme.TextSecondary());
                row = Row(
                    {Middle(pick), Middle(playLoop), HGap(4),
                     Stretch(FixedHeight(26, field(mPracticeLoopName, mPracticeLoopNameField, Tr("common.loopName")))),
                     names, HGap(4),
                     FixedWidth(64, FixedHeight(26, field(mPracticeLoopStart, mPracticeLoopStartField, "0.00"))),
                     HGap(3), FixedWidth(10, Middle(dash)), HGap(3),
                     FixedWidth(64, FixedHeight(26, field(mPracticeLoopEnd, mPracticeLoopEndField, "0.00"))), HGap(3),
                     FixedWidth(10, Middle(unit)), HGap(6), Middle(keep), Middle(erase)});

                if (std::exchange(mPracticeFocusLoopName, false))
                {
                    mSession.View().post([this, box = std::weak_ptr<el::basic_input_box>(mPracticeLoopName)] {
                        if (const auto b = box.lock(); b && FocusInView(mSession.View(), *b))
                        {
                            b->select_all();
                            mSession.View().refresh();
                        }
                    });
                }
            }
            else
            {
                auto name =
                    std::make_shared<Text>(mTheme, loop.name, 11.5f, active ? Weight::SemiBold : Weight::Regular);
                name->Colour(mTheme.Text()).Fixed(true);
                auto range = std::make_shared<Text>(mTheme, LoopRange(loop), 10.5f);
                range->Colour(mTheme.TextSecondary()).Fixed(true);

                std::vector<Ptr> topInfo{Middle(name), HGap(8), Middle(range)};

                if (loop.settings)
                {
                    if (std::abs(loop.settings->speed - 1.0) > 0.005)
                    {
                        auto spTxt = std::make_shared<Text>(
                            mTheme, std::to_string(static_cast<int>(std::llround(loop.settings->speed * 100.0))) + "%",
                            9.5f, Weight::SemiBold);
                        spTxt->Colour(mTheme.Text()).Fixed(true);
                        topInfo.push_back(HGap(6));
                        topInfo.push_back(
                            Middle(Rounded(mTheme.Accent().opacity(0.22f), 8.0f, Pad(6, 1, 6, 1, spTxt))));
                    }

                    if (std::abs(loop.settings->pitchSemitones) > 0.05)
                    {
                        char pBuf[24];
                        std::snprintf(pBuf, sizeof(pBuf), "%+.1f st", loop.settings->pitchSemitones);
                        auto ptTxt = std::make_shared<Text>(mTheme, pBuf, 9.5f, Weight::SemiBold);
                        ptTxt->Colour(mTheme.Text()).Fixed(true);
                        topInfo.push_back(HGap(6));
                        topInfo.push_back(
                            Middle(Rounded(mTheme.Accent().opacity(0.22f), 8.0f, Pad(6, 1, 6, 1, ptTxt))));
                    }
                }

                topInfo.push_back(Stretch());

                auto timeline =
                    std::make_shared<LoopTimelineBar>(mTheme, loop.startSec / dur, loop.endSec / dur, active);
                auto mainContent = Col({FixedHeight(20, Row(topInfo)), VGap(4), FixedHeight(3, timeline)});

                auto mainHit = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
                mainHit->AccessName(Tr("common.select", {{"name", loop.name}}));
                mainHit->Size(std::max(80.0f, width - 116.0f), 32);
                mainHit->onClick = [this, id] { mPractice->SelectLoop(id); };
                mainHit->onDoubleClick = [this, id] { mPractice->PlayLoopFromStart(id); };

                auto edit = std::make_shared<IconButton>(mTheme, mIcons, "ui-edit", IconButton::Look::Ghost);
                edit->Size(24, 24).IconSize(11);
                edit->AccessName(Tr("practice.editLoopNameAndTime"));
                edit->Tooltip(Tr("practice.editNameTime"));
                edit->onClick = [this, id] { EditPracticeLoop(id, true); };

                row = Row({Middle(pick), Middle(playLoop), HGap(6), Stretch(Over(mainContent, mainHit)), HGap(4),
                           Middle(edit), Middle(erase)});
            }

            const auto bg =
                active ? AmberTint(mTheme) : (editing ? mTheme.Accent().opacity(0.12f) : mTheme.Text().opacity(0.03f));
            loops.push_back(FixedHeight(editing ? 34 : 38, Rounded(bg, 7.0f, Pad(6, 4, 6, 4, row))));
            loops.push_back(VGap(5));
        }

        body.push_back(Col(loops));
    }
    else if (mPracticeSubTab == PracticeSubTab::Tab && tabAvailable)
    {
        auto openBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        openBtn->Size(96, 28).Label(Tr("common.openTab"), 11.0f);
        openBtn->Tooltip(Tr("jam.openAGuitarProMusicxml"));
        openBtn->onClick = [this] { mSession.Commands().BrowsePracticeToolTab(); };

        std::vector<Ptr> toolbar{openBtn};

        if (hasTab)
        {
            if (mPracticeTabTracks.size() > 1)
            {
                const std::string trackName =
                    (mPracticeTabTrackIdx >= 0 &&
                     static_cast<std::size_t>(mPracticeTabTrackIdx) < mPracticeTabTracks.size())
                        ? mPracticeTabTracks[static_cast<std::size_t>(mPracticeTabTrackIdx)]
                        : Tr("practice.track1");
                auto trackBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                trackBtn->Size(148, 28).Label(trackName, 11.0f).Caret(true);
                trackBtn->onClick = [this, b = trackBtn.get()] { OpenPracticeTabTrackMenu(b->Bounds()); };
                toolbar.push_back(HGap(6));
                toolbar.push_back(trackBtn);
            }

            const std::string staveLabel =
                mPracticeTabStaves == "scoretab"
                    ? Tr("common.notationTab")
                    : (mPracticeTabStaves == "score" ? Tr("common.notation") : Tr("common.tab"));
            auto stavesBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            stavesBtn->Size(116, 28).Label(staveLabel, 11.0f).Caret(true);
            stavesBtn->onClick = [this, b = stavesBtn.get()] { OpenPracticeTabStavesMenu(b->Bounds()); };
            toolbar.push_back(HGap(6));
            toolbar.push_back(stavesBtn);

            auto fileLabel = std::make_shared<Text>(mTheme, track.tab.fileName, 11.0f, Weight::Medium);
            fileLabel->Colour(mTheme.TextSecondary());
            toolbar.push_back(HGap(10));
            toolbar.push_back(Stretch(Middle(fileLabel)));

            auto closeBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            closeBtn->Size(28, 28).Label("\xE2\x9C\x95", 11.0f);
            closeBtn->Tooltip(Tr("practice.closeTablature"));
            closeBtn->onClick = [this] {
                mPracticeTabClosed = true;

                if (mPractice)
                {
                    mPracticeTabLoadedGen = mPractice->Track().tab.generation;
                }

                mPracticeTabTracks.clear();
                mPracticeTabTrackIdx = 0;

                if (mPracticeTabView)
                {
                    mPracticeTabView->Show(false);
                }

                Mark(kPage);
            };
            toolbar.push_back(closeBtn);
        }
        else
        {
            toolbar.push_back(Stretch());
        }

        body.push_back(FixedHeight(28, Row(toolbar)));
        body.push_back(VGap(8));

        if (!track.tab.error.empty())
        {
            auto err = std::make_shared<Text>(mTheme, track.tab.error, 11.0f);
            err->Colour(ErrorInk(mTheme));
            body.push_back(FixedHeight(20, err));
            body.push_back(VGap(6));
        }

        if (hasTab)
        {
            (void)EnsurePracticeTabWebView();
            const float tabHeight = std::clamp(ViewSize().y - 430.0f, 340.0f, 520.0f);
            auto slot = std::make_shared<PracticeTabSlot>(mTheme, tabHeight,
                                                          Tr("practice.loading", {{"fileName", track.tab.fileName}}));
            mPracticeTabSlot = slot;
            body.push_back(FixedHeight(tabHeight, slot));
            PushPracticeTabScore();
        }
        else
        {
            body.push_back(
                FixedHeight(44, Rounded(mTheme.Text().opacity(0.04f), 8.0f,
                                        Pad(12, 10, 12, 10, hintText(Tr("practice.openAGuitarProGp"), 11.0f)))));
        }
    }
    else if (mPracticeSubTab == PracticeSubTab::Stems && stemsFeature)
    {
        const auto& sm = track.smartMetronome;
        const auto& st = track.stems;

        auto fmtBpm = [](double bpm) {
            char buf[32];
            const double rounded = std::round(bpm * 10.0) / 10.0;

            if (std::abs(rounded - std::round(rounded)) < 0.05)
            {
                std::snprintf(buf, sizeof(buf), "%.0f", rounded);
            }
            else
            {
                std::snprintf(buf, sizeof(buf), "%.1f", rounded);
            }

            return std::string(buf);
        };

        // Smart Metronome block
        auto syncBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        syncBtn->Size(156, 28)
            .Label(sm.enabled ? Tr("practice.syncedToTrack") : Tr("practice.syncMetronomeFx"), 11.0f)
            .Disabled(!hasAudio || !sm.valid);

        if (sm.enabled)
        {
            syncBtn->Ink(mTheme.Accent());
        }

        syncBtn->onClick = [this, enabled = sm.enabled] {
            mSession.Commands().SetPracticeToolSmartMetronome({{"enabled", !enabled}});
        };
        body.push_back(
            FixedHeight(28, Row({Middle(Heading(mTheme, Tr("common.smartMetronome"))), Stretch(), syncBtn})));
        body.push_back(VGap(6));

        std::string readout = Tr("practice.loadABackingTrackTo");

        if (hasAudio && !sm.valid)
        {
            readout = Tr("practice.couldNotDetectASteady");
        }
        else if (hasAudio && sm.valid)
        {
            const bool speedDiff = std::abs(mPractice->Faders().speed - 1.0) > 0.005;
            readout =
                speedDiff
                    ? (Tr("practice.bpmBpm", {{"bpm", fmtBpm(sm.bpm)}, {"effectiveBpm", fmtBpm(sm.effectiveBpm)}}))
                    : (Tr("common.bpm", {{"tempo", fmtBpm(sm.bpm)}}));
            readout += "  \xC2\xB7  " + std::to_string(sm.timeSigNum) + "/" + std::to_string(sm.timeSigDen);

            if (sm.fromDrums)
            {
                readout += Tr("practice.drumsStem");
            }
        }

        auto readoutTxt = std::make_shared<Text>(mTheme, readout, 12.0f, Weight::Medium);
        readoutTxt->Colour(hasAudio && sm.valid ? mTheme.Text() : mTheme.TextSecondary());
        std::vector<Ptr> smRow{Middle(readoutTxt), Stretch()};

        if (hasAudio && sm.valid)
        {
            auto smallBtn = [this](const std::string& lbl, float w, std::function<void()> fn) {
                auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                b->Size(w, 26).Label(lbl, 10.5f);
                b->onClick = std::move(fn);
                return b;
            };
            smRow.push_back(smallBtn(
                "1/2x", 42, [this] { mSession.Commands().SetPracticeToolSmartMetronome({{"halfTime", true}}); }));
            smRow.push_back(HGap(4));
            smRow.push_back(smallBtn(
                "2x", 34, [this] { mSession.Commands().SetPracticeToolSmartMetronome({{"doubleTime", true}}); }));
            smRow.push_back(HGap(4));
            smRow.push_back(smallBtn(std::to_string(sm.timeSigNum) + "/" + std::to_string(sm.timeSigDen), 44,
                                     [this, curNum = sm.timeSigNum, curDen = sm.timeSigDen] {
                                         int nextNum = 4, nextDen = 4;

                                         if (curNum == 4 && curDen == 4)
                                         {
                                             nextNum = 3;
                                             nextDen = 4;
                                         }
                                         else if (curNum == 3 && curDen == 4)
                                         {
                                             nextNum = 6;
                                             nextDen = 8;
                                         }
                                         else if (curNum == 6 && curDen == 8)
                                         {
                                             nextNum = 5;
                                             nextDen = 4;
                                         }
                                         else if (curNum == 5 && curDen == 4)
                                         {
                                             nextNum = 7;
                                             nextDen = 8;
                                         }

                                         mSession.Commands().SetPracticeToolSmartMetronome(
                                             {{"timeSigNum", nextNum}, {"timeSigDen", nextDen}});
                                     }));
            smRow.push_back(HGap(4));
            smRow.push_back(smallBtn(Tr("practice.1Beat"), 56, [this] {
                mSession.Commands().SetPracticeToolSmartMetronome({{"nudgeBeats", -1}});
            }));
            smRow.push_back(HGap(4));
            smRow.push_back(smallBtn(Tr("common.1Beat"), 56, [this] {
                mSession.Commands().SetPracticeToolSmartMetronome({{"nudgeBeats", 1}});
            }));
            smRow.push_back(HGap(4));
            smRow.push_back(smallBtn(Tr("common.reDetect"), 68, [this] {
                mSession.Commands().SetPracticeToolSmartMetronome({{"reanalyze", true}});
            }));
        }

        body.push_back(FixedHeight(28, Row(smRow)));

        // Stem Separation & Multitrack Mixer block
        body.push_back(VGap(14));
        const bool busy = st.status == "downloading" || st.status == "separating";
        const bool ready = st.status == "ready";

        std::vector<Ptr> stemHdr{Middle(Heading(mTheme, Tr("practice.stemSeparationMultitrack"))), Stretch()};

        if (busy)
        {
            auto cancelBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            cancelBtn->Size(72, 28).Label(Tr("common.cancel"), 11.0f);
            cancelBtn->onClick = [this] { mSession.Commands().CancelPracticeToolStems(); };
            stemHdr.push_back(cancelBtn);
        }
        else if (ready)
        {
            auto resetBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            resetBtn->Size(86, 28).Label(Tr("common.resetMix"), 11.0f);
            resetBtn->onClick = [this] { mSession.Commands().ResetPracticeToolStems(); };
            stemHdr.push_back(resetBtn);
        }
        else
        {
            const std::string splitLabel = st.cachedAvailable ? Tr("practice.loadCachedStems")
                                                              : (st.modelDownloaded ? Tr("jam.splitInto6Stems")
                                                                                    : Tr("practice.downloadSplit55Mb"));
            auto splitBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            splitBtn->Size(168, 28).Label(splitLabel, 11.0f).Disabled(!hasAudio || !st.engineAvailable);
            splitBtn->onClick = [this] { mSession.Commands().SeparatePracticeToolStems(); };
            stemHdr.push_back(splitBtn);
        }

        body.push_back(FixedHeight(28, Row(stemHdr)));
        body.push_back(VGap(8));

        if (busy)
        {
            const int pct = static_cast<int>(std::round(std::clamp(st.progress, 0.0, 1.0) * 100.0));
            const std::string msg = st.stage.empty() ? (st.status == "downloading" ? Tr("practice.downloadingModel")
                                                                                   : Tr("practice.separatingStems"))
                                                     : st.stage;
            body.push_back(FixedHeight(20, hintText(msg + " (" + std::to_string(pct) + "%)", 11.0f)));
        }
        else if (ready)
        {
            static const std::array<const char*, 6> kOrder = {"guitar", "drums", "bass", "vocals", "piano", "other"};

            // Quick Guitar Mix Presets
            const std::string activePreset = DetectActiveStemPreset(st.stems);
            auto presetBtn = [this, &activePreset](const std::string& key, const std::string& label, float w,
                                                   std::function<void()> fn) {
                const bool isAct = activePreset == key;
                auto b = std::make_shared<IconButton>(mTheme, mIcons, "",
                                                      isAct ? IconButton::Look::Accent : IconButton::Look::Boxed);
                b->Size(w, 26).Label(label, 10.5f);
                b->onClick = std::move(fn);
                return b;
            };
            auto qmLbl = std::make_shared<Text>(mTheme, Tr("common.quickMix"), 11.0f, Weight::SemiBold);
            qmLbl->Colour(mTheme.TextSecondary()).Fixed(true);
            body.push_back(FixedHeight(
                28, Row({Middle(qmLbl), HGap(8),
                         presetBtn("no-guitar", Tr("jam.playAlongNoGuitar"), 148,
                                   [this] {
                                       for (const char* id : kOrder)
                                       {
                                           mSession.Commands().SetPracticeToolStem(id, std::nullopt,
                                                                                   std::string(id) == "guitar", false);
                                       }
                                   }),
                         HGap(6),
                         presetBtn("guitar-only", Tr("common.isolateGuitar"), 98,
                                   [this] {
                                       for (const char* id : kOrder)
                                       {
                                           mSession.Commands().SetPracticeToolStem(id, std::nullopt, false,
                                                                                   std::string(id) == "guitar");
                                       }
                                   }),
                         HGap(6),
                         presetBtn("rhythm", Tr("common.drumsBass"), 96,
                                   [this] {
                                       for (const char* id : kOrder)
                                       {
                                           const std::string sid(id);
                                           mSession.Commands().SetPracticeToolStem(
                                               id, std::nullopt, sid != "drums" && sid != "bass", false);
                                       }
                                   }),
                         HGap(6),
                         presetBtn("full", Tr("common.fullMix"), 70,
                                   [this] { mSession.Commands().ResetPracticeToolStems(); }),
                         Stretch()})));
            body.push_back(VGap(8));

            const bool anySolo = std::any_of(st.stems.begin(), st.stems.end(), [](const auto& c) { return c.solo; });
            const double waveStep = std::max(1.0, track.durationSec) / 2000.0;

            for (const char* idKey : kOrder)
            {
                const auto chIt =
                    std::find_if(st.stems.begin(), st.stems.end(), [idKey](const auto& ch) { return ch.id == idKey; });

                if (chIt == st.stems.end())
                {
                    continue;
                }

                const auto ch = *chIt;
                const bool silenced = anySolo ? !ch.solo : ch.muted;

                auto lbl = std::make_shared<Text>(mTheme, ch.label, 11.5f, Weight::SemiBold);
                lbl->Colour(silenced ? mTheme.TextMuted() : mTheme.Ink());

                auto muteBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                muteBtn->Size(24, 22).Label("M", 10.0f);

                if (ch.muted)
                {
                    muteBtn->Ink(ErrorInk(mTheme));
                }

                muteBtn->onClick = [this, stemId = ch.id, muted = ch.muted] {
                    mSession.Commands().SetPracticeToolStem(stemId, std::nullopt, !muted, std::nullopt);
                };

                auto soloBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                soloBtn->Size(24, 22).Label("S", 10.0f);

                if (ch.solo)
                {
                    soloBtn->Ink(AmberInk(mTheme));
                }

                soloBtn->onClick = [this, stemId = ch.id, solo = ch.solo] {
                    mSession.Commands().SetPracticeToolStem(stemId, std::nullopt, std::nullopt, !solo);
                };

                auto slider = std::make_shared<ParamSlider>(mTheme, "");
                const auto fmtPct = [](double g) {
                    return std::to_string(static_cast<int>(std::round(g * 100.0))) + "%";
                };
                slider->Update(std::clamp(ch.gain * 0.5, 0.0, 1.0), fmtPct(ch.gain));
                mLive.Bind(
                    slider,
                    [this, stemId = ch.id] {
                        if (!mPractice)
                        {
                            return 1.0;
                        }

                        const auto& stems = mPractice->Track().stems.stems;
                        const auto found = std::find_if(stems.begin(), stems.end(),
                                                        [&stemId](const auto& c) { return c.id == stemId; });
                        return found != stems.end() ? found->gain : 1.0;
                    },
                    [fmtPct](ParamSlider& sl, double g) { sl.Update(std::clamp(g * 0.5, 0.0, 1.0), fmtPct(g)); });
                slider->onChange = [this, stemId = ch.id, s = slider.get(), fmtPct](double pos) {
                    const double g = std::clamp(pos * 2.0, 0.0, 2.0);
                    s->Update(pos, fmtPct(g));
                    mSession.Commands().SetPracticeToolStem(stemId, g, std::nullopt, std::nullopt);
                };
                slider->onReset = [this, stemId = ch.id, s = slider.get(), fmtPct] {
                    s->Update(0.5, fmtPct(1.0));
                    mSession.Commands().SetPracticeToolStem(stemId, 1.0, std::nullopt, std::nullopt);
                };

                auto controls = Col({FixedHeight(22, Row({Middle(lbl), Stretch(), muteBtn, HGap(4), soloBtn})), VGap(2),
                                     FixedHeight(24, slider)});

                const auto& peaks = ch.waveformPeaks.empty() ? track.peaksL : ch.waveformPeaks;
                auto stemWave = std::make_shared<StemWave>(mTheme, StemAccentColour(mTheme, ch.id), peaks,
                                                           track.durationSec, silenced);
                stemWave->onSeek = [this](double sec) { mPractice->ClickAt(sec); };
                mLive.Bind(
                    stemWave,
                    [this, position, waveStep] {
                        const auto* active = mPractice->ActiveLoop();
                        return StemWaveShown{std::floor(position() / waveStep) * waveStep,
                                             active ? active->startSec : 0.0, active ? active->endSec : 0.0,
                                             active != nullptr};
                    },
                    [](StemWave& w, const StemWaveShown& shown) { w.Update(shown); });

                auto stemRow = Rounded(mTheme.Text().opacity(silenced ? 0.02f : 0.04f), 6.0f,
                                       Pad(8, 5, 8, 5, Row({FixedWidth(200, controls), HGap(10), Stretch(stemWave)})));
                body.push_back(FixedHeight(58, stemRow));
                body.push_back(VGap(5));
            }
        }
        else if (st.status == "error" && !st.error.empty())
        {
            auto errTxt = std::make_shared<Text>(mTheme, st.error, 11.0f);
            errTxt->Colour(ErrorInk(mTheme));
            body.push_back(FixedHeight(20, errTxt));
        }
        else
        {
            body.push_back(FixedHeight(20, hintText(st.cachedAvailable ? Tr("practice.separatedStemsAreCachedOn")
                                                                       : Tr("practice.splitsTheLoadedBackingTrack"),
                                                    10.5f)));
        }
    }
    else
    {
        // ── Links tab (plus project Tablature note) ──
        const bool canAdd = selected != projects.end();

        if (canAdd && selected->links.empty())
        {
            body.push_back(FixedHeight(24, hintText(Tr("practice.noLinksForThisProject"), 11.5f)));
        }

        if (canAdd)
        {
            const auto projectId = selected->id;

            for (const auto& link : selected->links)
            {
                const auto url = link.url;
                const auto linkId = link.id;
                const auto described = practice::DescribeLink(link);
                auto open = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
                open->Label(described, 11.5f).Ink(mTheme.Accent());
                open->Tooltip(url);
                open->onClick = [this, url] { mSession.Commands().OpenUrl(url); };
                auto address = std::make_shared<Text>(mTheme, url, 10.5f);
                address->Colour(mTheme.TextMuted());
                auto erase = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
                erase->Size(26, 26).Label("\xE2\x9C\x95", 11.0f);
                erase->AccessName(Tr("practice.removeLink"));
                erase->Tooltip(Tr("practice.removeLink"));
                erase->onClick = [this, projectId, linkId, described] {
                    OpenConfirm(Tr("practice.removeLink"), Tr("practice.removeTheLinkFromThis", {{"link", described}}),
                                Tr("practice.removeLink"),
                                [this, projectId, linkId] { mPractice->RemoveLink(projectId, linkId); });
                };
                body.push_back(FixedHeight(28, Row({FixedWidth(std::min(240.0f, width * 0.35f), open), HGap(8),
                                                    Stretch(Middle(address)), erase})));
            }
        }

        auto titleField = field(mPracticeLinkTitle, mPracticeLinkTitleField, Tr("common.titleOptional"));
        auto urlField = field(mPracticeLinkUrl, mPracticeLinkUrlField, "https://... e.g. the tablature");
        mPracticeLinkUrl->on_enter = [this](std::string_view) {
            AddPracticeLinkInline();
            return true;
        };
        auto add = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        add->Size(84, 30).Label(Tr("common.addLink"), 11.0f).Disabled(!canAdd);
        add->onClick = [this] { AddPracticeLinkInline(); };
        body.push_back(VGap(4));
        body.push_back(FixedHeight(30, Row({FixedWidth(std::min(200.0f, width * 0.3f), FixedHeight(30, titleField)),
                                            HGap(6), Stretch(FixedHeight(30, urlField)), HGap(6), add})));
        body.push_back(VGap(6));
        body.push_back(FixedHeight(18, hintText(canAdd ? Tr("practice.linksAreKeptWithAs", {{"name", selected->name}})
                                                       : Tr("practice.saveTheTrackAsA"))));

        if (selected != projects.end() && selected->kept.contains("tab") && selected->kept["tab"].is_object())
        {
            body.push_back(VGap(12));
            body.push_back(
                FixedHeight(18, hintText(Tr("practice.tabIsKeptWithThis",
                                            {{"kept", selected->kept["tab"].value("fileName", std::string("tab"))}}),
                                         10.5f)));
        }
    }

    body.push_back(VGap(20));
    return Col(body);
}

void Shell::OpenPracticeMix()
{
    if (!mPractice)
    {
        return;
    }

    std::vector<Ptr> rows;

    for (const auto fader : {Fader::Volume, Fader::Balance})
    {
        const auto& spec = practice::SpecFor(fader);
        auto slider = std::make_shared<ParamSlider>(mTheme, TrText(spec.label));
        const double cur = practice::FaderValue(mPractice->Faders(), fader);
        slider->Update(practice::FaderToSlider(fader, cur), practice::FormatFader(fader, cur));
        slider->onChange = [this, fader, s = slider.get()](double position) {
            const double v = practice::SliderToFader(fader, position);
            mPractice->SetFader(fader, v, false);
            s->Update(position, practice::FormatFader(fader, v));
        };
        slider->onRelease = [this, fader] {
            mPractice->SetFader(fader, practice::FaderValue(mPractice->Faders(), fader), true);
        };
        slider->onReset = [this, fader, s = slider.get()] {
            const double def = practice::SpecFor(fader).def;
            mPractice->SetFader(fader, def, true);
            s->Update(practice::FaderToSlider(fader, def), practice::FormatFader(fader, def));
        };
        rows.push_back(FixedHeight(36, slider));
        rows.push_back(VGap(6));
    }

    const bool eqActive = practice::IsEqShaping(mPractice->GetEq());
    auto eqBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    eqBtn->Size(130, 30).Label(eqActive ? Tr("practice.backingEqOn") : Tr("practice.backingEq"), 11.0f).Lit(eqActive);

    if (eqActive)
    {
        eqBtn->Ink(mTheme.Accent());
    }

    eqBtn->onClick = [this] {
        CloseOverlay();
        OpenPracticeEq();
    };
    rows.push_back(VGap(4));
    rows.push_back(FixedHeight(30, Row({eqBtn, Stretch()})));
    rows.push_back(VGap(8));
    auto hint = std::make_shared<Text>(mTheme, Tr("jam.doubleClickAnySliderTo"), 10.5f);
    hint->Colour(mTheme.TextMuted());
    rows.push_back(FixedHeight(18, hint));

    DialogParts parts;
    parts.title = Tr("jam.trackMixAndEq");
    parts.width = 360.0f;
    parts.height = 280.0f;
    parts.body = Col(rows);
    parts.actions = {DialogButton(Tr("common.done"), [this] { CloseOverlay(); }, true)};
    ShowDialog(std::move(parts));
}

bool Shell::PracticeTabAvailable() const
{
    return nanoq::WebView::IsSupported() && !mJamWebViewUnavailable && !FindAlphaTabDir().empty();
}

nanoq::WebView* Shell::EnsurePracticeTabWebView()
{
    if (mPracticeTabView && mPracticeTabView->Failed())
    {
        mPracticeTabView.reset();
        mPracticeTabPageReady = false;
        mJamWebViewUnavailable = true;
        Mark(kPage);
        return nullptr;
    }

    if (!mPracticeTabView && PracticeTabAvailable())
    {
        nanoq::WebView::Options options;
        options.dataFolder = nanoq::ProfileFolder() / "webview";
        options.allowNavigation = [](const std::string& url) {
            return url.rfind("about:", 0) == 0 || url.rfind("data:", 0) == 0 ||
                   url.rfind("https://nanoq.local/", 0) == 0 || url.rfind("file://", 0) == 0;
        };
        options.openExternal = [this, alive = std::weak_ptr<bool>(mAlive)](const std::string& url) {
            if (alive.lock())
            {
                mSession.Commands().OpenUrl(url);
            }
        };
        options.onMessage = [this, alive = std::weak_ptr<bool>(mAlive)](const std::string& raw) {
            if (!alive.lock())
            {
                return;
            }

            const auto msg = nlohmann::json::parse(raw, nullptr, false);

            if (!msg.is_object())
            {
                return;
            }

            const std::string type = msg.value("type", std::string{});

            if (type == "ready")
            {
                mPracticeTabPageReady = true;
                mPracticeTabLoadedGen = 0; // force initial score push now that JS is ready
                PushPracticeTabScore();
            }
            else if (type == "tracks")
            {
                std::vector<std::string> names;

                if (const auto it = msg.find("tracks"); it != msg.end() && it->is_array())
                {
                    for (const auto& t : *it)
                    {
                        if (t.is_string())
                        {
                            names.push_back(t.get<std::string>());
                        }
                    }
                }

                mPracticeTabTracks = std::move(names);

                if (mPracticeTabTrackIdx >= static_cast<int>(mPracticeTabTracks.size()))
                {
                    mPracticeTabTrackIdx = 0;
                }

                Mark(kPage);
            }
            else if (type == "seek" && mPractice && mPractice->HasAudio())
            {
                const double ms = msg.value("ms", -1.0);

                if (ms >= 0.0 && std::isfinite(ms))
                {
                    mPractice->ClickAt(ms / 1000.0);
                }
            }
        };

        mPracticeTabView = nanoq::WebView::Create(static_cast<void*>(mSession.View().host()), std::move(options));

        if (!mPracticeTabView)
        {
            mJamWebViewUnavailable = true;
            Mark(kPage);
            return nullptr;
        }

        mPracticeTabPageReady = false;
        mPracticeTabView->LoadHtml(BuildAlphaTabViewerHtml(), FindAlphaTabDir());
    }

    return mPracticeTabView.get();
}

void Shell::PushPracticeTabScore()
{
    if (!mPractice || !mPracticeTabView || !mPracticeTabPageReady || mPracticeTabClosed)
    {
        return;
    }

    const auto& tab = mPractice->Track().tab;

    if (tab.dataBase64.empty() || tab.generation == mPracticeTabLoadedGen)
    {
        return;
    }

    mPracticeTabLoadedGen = tab.generation;
    mPracticeTabTrackIdx = 0;
    const std::string js = "window.__tabLoad(" + nlohmann::json(tab.dataBase64).dump() + "," +
                           std::to_string(mPracticeTabTrackIdx) + "," + nlohmann::json(mPracticeTabStaves).dump() +
                           ");";
    mPracticeTabView->EvalJs(js);
}

void Shell::SyncPracticeTabWebView(bool covered, float scale, float dpi)
{
    if (!mPracticeTabView)
    {
        return;
    }

    if (mPracticeTabView->Failed())
    {
        mPracticeTabView.reset();
        mPracticeTabPageReady = false;
        mJamWebViewUnavailable = true;
        Mark(kPage);
        return;
    }

    const bool hasTab = mPractice && !mPracticeTabClosed && !mPractice->Track().tab.dataBase64.empty();
    const bool wanted =
        mPage == Page::Jam && mJamSection == JamSection::Practice && mPracticeSubTab == PracticeSubTab::Tab && hasTab;
    const auto slot = mPracticeTabSlot.lock();
    const auto bounds = slot ? slot->Bounds() : std::nullopt;

    if (!wanted || covered || !bounds)
    {
        mPracticeTabView->Show(false);
        return;
    }

    const float stageTop = mWide ? WideHeaderHeight() : metrics::TopBarHeight();
    const float stageBottom = ViewSize().y - (mWide ? metrics::kWideFooterHeight : metrics::FooterHeight()) -
                              (mLooperOpen ? LooperStripHeight() : 0.0f);
    const float visTop = std::max(bounds->top, stageTop);
    const float visBottom = std::min(bounds->bottom, stageBottom);

    if (visBottom - visTop < 40.0f || bounds->right <= bounds->left)
    {
        mPracticeTabView->Show(false);
        return;
    }

    const float k = scale * dpi;
    const int x = static_cast<int>(std::lround(bounds->left * k));
    const int y = static_cast<int>(std::lround(visTop * k));
    mPracticeTabView->Place(x, y, static_cast<int>(std::lround(bounds->right * k)) - x,
                            static_cast<int>(std::lround(visBottom * k)) - y);
    mPracticeTabView->Show(true);

    PushPracticeTabScore();

    if (mPracticeTabPageReady && mPractice && mPractice->HasAudio())
    {
        const double sec = mPractice->PositionNow(guitarfx::uiclient::LooperClockNow());
        const long posMs = static_cast<long>(std::llround(sec * 1000.0));

        if (std::abs(posMs - mPracticeTabLastPosMs) >= 30)
        {
            mPracticeTabLastPosMs = posMs;
            mPracticeTabView->EvalJs("window.__tabTick(" + std::to_string(posMs) + ");");
        }
    }
}

void Shell::OpenPracticeTabTrackMenu(el::rect anchor)
{
    std::vector<MenuItem> items;

    for (std::size_t i = 0; i < mPracticeTabTracks.size(); ++i)
    {
        const int idx = static_cast<int>(i);
        items.push_back({mPracticeTabTracks[i], idx == mPracticeTabTrackIdx, false, [this, idx] {
                             mPracticeTabTrackIdx = idx;

                             if (mPracticeTabView && mPracticeTabPageReady)
                             {
                                 mPracticeTabView->EvalJs("window.__tabSetTrack(" + std::to_string(idx) + ");");
                             }

                             Mark(kPage);
                         }});
    }

    OpenDropdown(anchor, std::move(items), 220.0f);
}

void Shell::OpenPracticeTabStavesMenu(el::rect anchor)
{
    static const std::array<std::pair<const char*, const char*>, 3> kChoices = {
        {{"tab", Tr("common.tab")}, {"scoretab", Tr("common.notationTab")}, {"score", Tr("common.notation")}}};
    std::vector<MenuItem> items;

    for (const auto& [key, label] : kChoices)
    {
        const std::string mode(key);
        items.push_back({label, mPracticeTabStaves == mode, false, [this, mode] {
                             mPracticeTabStaves = mode;

                             if (mPracticeTabView && mPracticeTabPageReady)
                             {
                                 mPracticeTabView->EvalJs("window.__tabSetStaves(" + nlohmann::json(mode).dump() +
                                                          ");");
                             }

                             Mark(kPage);
                         }});
    }

    OpenDropdown(anchor, std::move(items), 160.0f);
}

void Shell::OpenPracticeProjects(el::rect anchor)
{
    const auto projects = mPractice->Projects();
    std::vector<MenuItem> items;

    for (const auto& project : projects)
    {
        const auto id = project.id;
        const auto name = project.name;
        MenuItem item{project.name, project.id == mPractice->SelectedProjectId(), false, [this, id, name] {
                          if (!mPractice->LoadProject(id))
                          {
                              ShowToast(Tr("practice.openTheTrackFirst"),
                                        Tr("practice.wasMadeFromADropped", {{"name", name}}), true);
                          }
                      }};
        item.detail = project.fileTitle + (project.presetName.empty() ? "" : " \xC2\xB7 " + project.presetName);
        items.push_back(std::move(item));
    }

    OpenDropdown(anchor, std::move(items), 300.0f);
}

void Shell::SavePracticeProject()
{
    const auto text = mPracticeNameBox ? mPracticeNameBox->get_utf8() : std::string();
    const auto first = text.find_first_not_of(" \t");
    const auto name =
        first == std::string::npos ? std::string() : text.substr(first, text.find_last_not_of(" \t") - first + 1);

    if (!mPractice->HasAudio())
    {
        ShowToast(Tr("practice.nothingToSave"), Tr("practice.loadABackingTrackFirst"), true);
        return;
    }

    if (name.empty())
    {
        ShowToast(Tr("practice.nameTheProject"), Tr("practice.typeANameBeforeSaving"), true);
        return;
    }

    const bool withPreset = mPracticeIncludePreset && !mState.activePresetId.empty();
    const auto save = [this, name, withPreset](bool existed) {
        if (!mPractice->SaveProject(name, withPreset))
        {
            ShowToast(Tr("practice.tooManySavedProjects"), Tr("practice.deleteOneBeforeSavingAnother"), true);
            return;
        }

        mPracticeNameFor = "-"; // the name box follows the project saved
        ShowToast(existed ? Tr("practice.projectUpdated", {{"name", name}})
                          : Tr("practice.projectSaved", {{"name", name}}),
                  "", false);
    };
    // Saving over the same name updates that project, once asked (projectsPanel.ts).
    const auto lower = [](std::string s) {
        std::transform(s.begin(), s.end(), s.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
        return s;
    };
    const auto projects = mPractice->Projects();
    const auto existing = std::find_if(projects.begin(), projects.end(),
                                       [&](const practice::Project& p) { return lower(p.name) == lower(name); });

    if (existing == projects.end())
    {
        save(false);
        return;
    }

    OpenConfirm(Tr("practice.overwriteProject"), Tr("practice.overwriteTheSavedProject", {{"name", existing->name}}),
                Tr("practice.overwriteProject"), [save] { save(true); });
}

void Shell::DeletePracticeProject()
{
    const auto projects = mPractice->Projects();
    const auto it = std::find_if(projects.begin(), projects.end(),
                                 [this](const practice::Project& p) { return p.id == mPractice->SelectedProjectId(); });

    if (it == projects.end())
    {
        return;
    }

    const auto count = it->links.size();
    const std::string linkNote = count == 0 ? std::string() : Tr("practice.itsSavedLinksGoWith", {{"count", count}});
    OpenConfirm(Tr("practice.deleteProject"),
                Tr("practice.deleteTheSavedProjectThe", {{"name", it->name}, {"linkNote", linkNote}}),
                Tr("practice.deleteProject"), [this, id = it->id] { mPractice->DeleteProject(id); });
}

void Shell::EditPracticeLoop(const std::string& loopId, bool focus)
{
    if (!mPracticeEditingLoop.empty() && mPracticeEditingLoop != loopId)
    {
        CommitPracticeLoopEdit(true);
    }

    const auto& loops = mPractice->Loops();
    const auto it =
        std::find_if(loops.begin(), loops.end(), [&loopId](const practice::Loop& l) { return l.id == loopId; });

    if (it == loops.end())
    {
        return;
    }

    const auto make = [](std::shared_ptr<el::basic_input_box>& box, Ptr& element, const char* placeholder) {
        if (!box)
        {
            auto [e, b] = el::input_box(placeholder, Font(Weight::Regular), 1.0f);
            box = b;
            element = el::share(std::move(e));
        }
    };
    make(mPracticeLoopName, mPracticeLoopNameField, Tr("common.loopName"));
    make(mPracticeLoopStart, mPracticeLoopStartField, "0.00");
    make(mPracticeLoopEnd, mPracticeLoopEndField, "0.00");
    char start[32], end[32];
    std::snprintf(start, sizeof(start), "%.2f", it->startSec);
    std::snprintf(end, sizeof(end), "%.2f", it->endSec);
    mPracticeLoopName->set_text(it->name);
    mPracticeLoopStart->set_text(start);
    mPracticeLoopEnd->set_text(end);

    for (auto* box : {mPracticeLoopName.get(), mPracticeLoopStart.get(), mPracticeLoopEnd.get()})
    {
        box->on_enter = [this](std::string_view) {
            CommitPracticeLoopEdit(true);
            return true;
        };
        box->on_escape = [this] { CommitPracticeLoopEdit(false); };
    }

    mPracticeEditingLoop = loopId;
    Mark(kPage);

    // The row is built on the next rebuild; the name takes the focus there.
    mPracticeFocusLoopName = focus;
}

void Shell::CommitPracticeLoopEdit(bool keep)
{
    const auto id = mPracticeEditingLoop;

    if (id.empty())
    {
        return;
    }

    if (keep && mPracticeLoopName && mPracticeLoopStart && mPracticeLoopEnd)
    {
        const auto parseTime = [](const std::string& raw) -> std::optional<double> {
            const auto first = raw.find_first_not_of(" \t\r\n");

            if (first == std::string::npos)
            {
                return std::nullopt;
            }

            const auto last = raw.find_last_not_of(" \t\r\n");
            const std::string trimmed = raw.substr(first, last - first + 1);
            const auto colon = trimmed.find(':');

            if (colon != std::string::npos)
            {
                char* stopM = nullptr;
                char* stopS = nullptr;
                const std::string mPart = trimmed.substr(0, colon);
                const std::string sPart = trimmed.substr(colon + 1);
                const double mins = std::strtod(mPart.c_str(), &stopM);
                const double secs = std::strtod(sPart.c_str(), &stopS);

                if (stopM == mPart.c_str() || *stopM != '\0' || stopS == sPart.c_str() || *stopS != '\0' ||
                    !std::isfinite(mins) || !std::isfinite(secs) || mins < 0.0 || secs < 0.0 || secs >= 60.0)
                {
                    return std::nullopt;
                }

                return mins * 60.0 + secs;
            }

            char* stop = nullptr;
            const double val = std::strtod(trimmed.c_str(), &stop);

            if (stop == trimmed.c_str() || *stop != '\0' || !std::isfinite(val) || val < 0.0)
            {
                return std::nullopt;
            }

            return val;
        };

        const auto start = parseTime(mPracticeLoopStart->get_utf8());
        const auto end = parseTime(mPracticeLoopEnd->get_utf8());

        if (!start || !end || *end <= *start)
        {
            ShowToast(Tr("practice.timesNotSet"), Tr("practice.theEndMustComeAfter"), true);
            return;
        }

        const auto name = mPracticeLoopName->get_utf8();

        if (name.find_first_not_of(" \t") != std::string::npos)
        {
            mPractice->RenameLoop(id, name);
        }

        mPractice->SetLoopTimes(id, *start, *end);
    }

    mPracticeEditingLoop.clear();
    Mark(kPage);
}

void Shell::OpenPracticeLoopNames(el::rect anchor)
{
    // The song sections, numbered past those already used (the web's name datalist).
    std::vector<std::string> names;

    for (const auto& l : mPractice->Loops())
    {
        if (l.id != mPracticeEditingLoop)
        {
            names.push_back(l.name);
        }
    }

    std::vector<MenuItem> items;

    for (const auto& base : guitarfx::uiclient::shared::kLoopNameTemplates)
    {
        const auto name = practice::SuggestLoopTemplateName(base, names);
        items.push_back({name, false, false, [this, name] {
                             if (mPracticeLoopName)
                             {
                                 mPracticeLoopName->set_text(name);
                                 mSession.View().refresh();
                             }
                         }});
    }

    OpenDropdown(anchor, std::move(items), 180.0f);
}

void Shell::AddPracticeLinkInline()
{
    const auto projectId = mPractice->SelectedProjectId();

    if (projectId.empty() || !mPracticeLinkUrl)
    {
        return;
    }

    const auto url = mPracticeLinkUrl->get_utf8();

    if (url.find_first_not_of(" \t") == std::string::npos)
    {
        FocusInView(mSession.View(), *mPracticeLinkUrl);
        return;
    }

    const auto result = mPractice->AddLink(projectId, mPracticeLinkTitle ? mPracticeLinkTitle->get_utf8() : "", url);

    if (result == "invalid-url")
    {
        ShowToast(Tr("practice.notAWebAddress"), Tr("practice.pasteALinkThatStarts"), true);
        return;
    }

    if (result == "too-many")
    {
        ShowToast(Tr("practice.linkNotAdded"), Tr("practice.aProjectKeepsUpTo"), true);
        return;
    }

    if (result != "added")
    {
        ShowToast(Tr("practice.linkNotAdded"), Tr("practice.saveTheProjectFirst"), true);
        return;
    }

    mPracticeLinkUrl->set_text("");

    if (mPracticeLinkTitle)
    {
        mPracticeLinkTitle->set_text("");
    }
}

namespace
{
/// A file the Practice Tool plays as its track: WAV, AIFF or MP3.
bool IsPracticeTrackFile(const std::string& path)
{
    const auto lower = Lower(path);

    for (const char* ext : {".wav", ".aiff", ".aif", ".mp3"})
    {
        if (lower.size() > std::strlen(ext) &&
            lower.compare(lower.size() - std::strlen(ext), std::strlen(ext), ext) == 0)
        {
            return true;
        }
    }

    return false;
}
} // namespace

bool Shell::DropPracticeTrack(const std::vector<std::string>& paths)
{
    if (mPage != Page::Jam || mJamSection != JamSection::Practice || !mPractice)
    {
        return false;
    }

    for (const auto& path : paths)
    {
        if (IsPracticeTrackFile(path))
        {
            // The path straight through: unlike the web view, a native drop has it. A new
            // track resets the faders: ask first when one is loaded, as Browse does.
            if (!mPractice->HasAudio())
            {
                mSession.Commands().LoadPracticeToolFile(path);
            }
            else
            {
                OpenConfirm(Tr("practice.loadANewFile"), Tr("practice.volumeBalanceSpeedAndPitch"),
                            Tr("practice.loadNewFile"),
                            [this, path] { mSession.Commands().LoadPracticeToolFile(path); });
            }

            return true;
        }
    }

    return false;
}

void Shell::TrackPracticeDrop(const std::vector<std::string>& paths, bool leaving)
{
    // Lit while a track is held over the Practice Tool (.is-drag-over); the waveform binds to it.
    const bool over = !leaving && mPage == Page::Jam && mJamSection == JamSection::Practice && mPractice &&
                      !paths.empty() && IsPracticeTrackFile(paths.front());
    mPracticeDragOver = over;
}
} // namespace nanoq::ui
