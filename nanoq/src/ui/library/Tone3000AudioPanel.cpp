#include "ui/library/Tone3000AudioPanel.h"

#include "ui/UiText.h"
#include "ui/library/Tone3000Parts.h"
#include "uiclient/ToneService.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <thread>

#if defined(__APPLE__)
    #include <TargetConditionals.h>
#endif

namespace nanoq::ui
{
namespace t3 = guitarfx::uiclient::tone3000;

namespace
{
constexpr float kWaveHeight = 68.0f;
constexpr float kHandleReach = 10.0f;

int RoundTenth(double sec)
{
    return static_cast<int>(std::lround(sec * 10.0));
}

std::string FormatTimeSec(double sec)
{
    const double safe = sec > 0.0 ? sec : 0.0;
    const int mins = static_cast<int>(safe / 60.0);
    const double rem = safe - static_cast<double>(mins) * 60.0;
    const int whole = static_cast<int>(rem);
    const int tenths = static_cast<int>(std::floor((rem - static_cast<double>(whole)) * 10.0));
    char buf[32];
    std::snprintf(buf, sizeof(buf), "%d:%02d.%d", mins, whole, std::clamp(tenths, 0, 9));
    return buf;
}

std::string FormatSnippetReadout(double startSec, double endSec)
{
    const double span = std::max(0.0, endSec - startSec);
    char spanBuf[32];
    std::snprintf(spanBuf, sizeof(spanBuf), "%.1f s", span);
    return Tr("tone3000.snippet",
              {{"startSec", FormatTimeSec(startSec)}, {"endSec", FormatTimeSec(endSec)}, {"spanBuf", spanBuf}});
}

void ClampSnippetBounds(double& startSec, double& endSec, double durationSec, int movedEdge)
{
    startSec = std::clamp(startSec, 0.0, durationSec);
    endSec = std::clamp(endSec, 0.0, durationSec);

    if (endSec < startSec)
    {
        std::swap(startSec, endSec);
    }

    const double minSpan = std::min(durationSec, t3::kTone2VecMinSeconds);
    const double maxSpan = std::min(durationSec, t3::kTone2VecMaxSeconds);

    if (endSec - startSec < minSpan)
    {
        if (movedEdge == 0)
        {
            startSec = std::max(0.0, endSec - minSpan);
            endSec = std::min(durationSec, startSec + minSpan);
        }
        else
        {
            endSec = std::min(durationSec, startSec + minSpan);
            startSec = std::max(0.0, endSec - minSpan);
        }
    }

    if (endSec - startSec > maxSpan)
    {
        if (movedEdge == 0)
        {
            endSec = std::min(durationSec, startSec + maxSpan);
        }
        else
        {
            startSec = std::max(0.0, endSec - maxSpan);
        }
    }
}

/// Interactive single-lane waveform with draggable start/end handles clamped to 2-60 s.
class AudioSnippetWave final : public el::element, public Drawn, public Focusable
{
  public:
    AudioSnippetWave(const Theme& theme, std::shared_ptr<Tone3000AudioSearchState> state,
                     std::function<void(double, double)> onCommit)
        : mTheme(theme), mState(std::move(state)), mOnCommit(std::move(onCommit))
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info;
        info.role = AccessRole::Slider;
        info.name = Tr("tone3000.audioSnippetWaveformSelection");

        if (mState && mState->source)
        {
            info.value = FormatSnippetReadout(mState->source->startSec, mState->source->endSec);
        }

        return info;
    }

    bool wants_focus() const override
    {
        return mState && mState->source && mState->source->durationSec >= t3::kTone2VecMinSeconds;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{120.0f, kWaveHeight}, {el::full_extent, kWaveHeight}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;

        cnv.fill_style(mTheme.Pick(el::rgba(0, 0, 0, 72), el::rgba(0, 0, 0, 14)));
        cnv.fill_round_rect(b, 6.0f);
        cnv.stroke_style(HasFocus() ? mTheme.Accent() : mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 6.0f);

        if (!mState || !mState->source || mState->source->peaks.empty() || mState->source->durationSec <= 0.0)
        {
            return;
        }

        const auto& src = *mState->source;
        const auto toX = [&](double sec) {
            return b.left + static_cast<float>(std::clamp(sec / src.durationSec, 0.0, 1.0)) * b.width();
        };

        const float x0 = toX(src.startSec);
        const float x1 = toX(src.endSec);

        // Shade outside the selected snippet so the active window stands out.
        cnv.fill_style(el::rgba(0, 0, 0, 72));

        if (x0 > b.left)
        {
            cnv.fill_rect(el::rect{b.left, b.top, x0, b.bottom});
        }

        if (x1 < b.right)
        {
            cnv.fill_rect(el::rect{x1, b.top, b.right, b.bottom});
        }

        // Centre line.
        const float midY = b.top + b.height() * 0.5f;
        cnv.fill_style(mTheme.Border().opacity(0.6f));
        cnv.fill_rect(el::rect{b.left, midY, b.right, midY + 1.0f});

        // Mono peak trace.
        const float half = b.height() * 0.5f - 6.0f;
        const float step = b.width() / static_cast<float>(src.peaks.size());
        cnv.fill_style(mTheme.Accent().opacity(0.88f));

        for (std::size_t i = 0; i < src.peaks.size(); ++i)
        {
            const float px = b.left + step * static_cast<float>(i);
            const float amp = std::max(1.0f, std::clamp(src.peaks[i], 0.0f, 1.0f) * half);
            cnv.fill_rect(el::rect{px, midY - amp, px + std::max(1.0f, step - 0.5f), midY + amp});
        }

        // Highlight selected window & handles.
        cnv.fill_style(mTheme.Accent().opacity(0.16f));
        cnv.fill_rect(el::rect{x0, b.top, x1, b.bottom});

        const auto edgeCol = mTheme.Accent();

        for (int edge = 0; edge < 2; ++edge)
        {
            const float ex = edge == 0 ? x0 : x1;
            cnv.fill_style(edgeCol);
            cnv.fill_rect(el::rect{ex - 1.0f, b.top, ex + 1.0f, b.bottom});
            cnv.fill_round_rect(el::rect{ex - 4.5f, midY - 8.0f, ex + 4.5f, midY + 8.0f}, 4.0f);

            if (HasFocus() && mKeyEdge == edge)
            {
                cnv.stroke_style(mTheme.Ink());
                cnv.line_width(1.5f);
                cnv.stroke_round_rect(el::rect{ex - 6.0f, midY - 10.0f, ex + 6.0f, midY + 10.0f}, 5.0f);
            }
        }
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state != el::mouse_button::left || !mState || !mState->source ||
            mState->source->durationSec < t3::kTone2VecMinSeconds)
        {
            return false;
        }

        auto& src = *mState->source;
        const double sec = At(ctx, btn.pos);

        if (btn.down)
        {
            mAnchor = sec;
            mAnchorX = btn.pos.x;
            const float x0 = X(ctx, src.startSec);
            const float x1 = X(ctx, src.endSec);
            const float d0 = std::abs(btn.pos.x - x0);
            const float d1 = std::abs(btn.pos.x - x1);

            if (std::min(d0, d1) <= kHandleReach)
            {
                mMode = Mode::Edge;
                mEdge = d0 <= d1 ? 0 : 1;
                mKeyEdge = mEdge;
            }
            else
            {
                mMode = Mode::Pending;
                mKeyEdge = d0 <= d1 ? 0 : 1;
            }

            ctx.view.refresh(ctx);
            return true;
        }

        const auto mode = mMode;
        mMode = Mode::None;

        if ((mode == Mode::Edge || mode == Mode::Sweep) && mOnCommit)
        {
            mOnCommit(src.startSec, src.endSec);
        }

        ctx.view.refresh(ctx);
        return true;
    }

    void drag(const el::context& ctx, el::mouse_button btn) override
    {
        if (!mState || !mState->source || mState->source->durationSec < t3::kTone2VecMinSeconds || mMode == Mode::None)
        {
            return;
        }

        auto& src = *mState->source;
        const double sec = At(ctx, btn.pos);

        if (mMode == Mode::Pending && std::abs(btn.pos.x - mAnchorX) > 4.0f)
        {
            mMode = Mode::Sweep;
        }

        if (mMode == Mode::Sweep)
        {
            double s = std::min(mAnchor, sec);
            double e = std::max(mAnchor, sec);
            const int moving = sec >= mAnchor ? 1 : 0;
            ClampSnippetBounds(s, e, src.durationSec, moving);
            src.startSec = s;
            src.endSec = e;
            ctx.view.refresh(ctx);
            return;
        }

        if (mMode == Mode::Edge)
        {
            double s = mEdge == 0 ? sec : src.startSec;
            double e = mEdge == 1 ? sec : src.endSec;

            if (s > e)
            {
                std::swap(s, e);
                mEdge = 1 - mEdge;
                mKeyEdge = mEdge;
            }

            ClampSnippetBounds(s, e, src.durationSec, mEdge);
            src.startSec = s;
            src.endSec = e;
            ctx.view.refresh(ctx);
        }
    }

    bool key(const el::context& ctx, el::key_info k) override
    {
        if (k.action == el::key_action::release || !mState || !mState->source ||
            mState->source->durationSec < t3::kTone2VecMinSeconds)
        {
            return false;
        }

        auto& src = *mState->source;
        const bool shift = (k.modifiers & el::mod_shift) != 0;
        const double step = shift ? 1.0 : 0.2;

        if (k.key == el::key_code::up || k.key == el::key_code::down)
        {
            mKeyEdge = 1 - mKeyEdge;
            ctx.view.refresh(ctx);
            return true;
        }

        double s = src.startSec;
        double e = src.endSec;

        if (k.key == el::key_code::left)
        {
            (mKeyEdge == 0 ? s : e) -= step;
        }
        else if (k.key == el::key_code::right)
        {
            (mKeyEdge == 0 ? s : e) += step;
        }
        else if (k.key == el::key_code::home)
        {
            (mKeyEdge == 0 ? s : e) = 0.0;
        }
        else if (k.key == el::key_code::end)
        {
            (mKeyEdge == 0 ? s : e) = src.durationSec;
        }
        else
        {
            return false;
        }

        ClampSnippetBounds(s, e, src.durationSec, mKeyEdge);
        src.startSec = s;
        src.endSec = e;

        if (mOnCommit)
        {
            mOnCommit(src.startSec, src.endSec);
        }

        ctx.view.refresh(ctx);
        return true;
    }

  private:
    enum class Mode
    {
        None,
        Pending,
        Edge,
        Sweep
    };

    [[nodiscard]] double At(const el::context& ctx, el::point pos) const
    {
        if (!mState || !mState->source || ctx.bounds.width() <= 0.0f)
        {
            return 0.0;
        }

        const double ratio = std::clamp(
            static_cast<double>(pos.x - ctx.bounds.left) / static_cast<double>(ctx.bounds.width()), 0.0, 1.0);
        return ratio * mState->source->durationSec;
    }

    [[nodiscard]] float X(const el::context& ctx, double sec) const
    {
        if (!mState || !mState->source || mState->source->durationSec <= 0.0)
        {
            return ctx.bounds.left;
        }

        const double ratio = std::clamp(sec / mState->source->durationSec, 0.0, 1.0);
        return ctx.bounds.left + static_cast<float>(ratio) * ctx.bounds.width();
    }

    const Theme& mTheme;
    std::shared_ptr<Tone3000AudioSearchState> mState;
    std::function<void(double, double)> mOnCommit;
    Mode mMode = Mode::None;
    int mEdge = 0;
    int mKeyEdge = 0;
    double mAnchor = 0.0;
    float mAnchorX = 0.0f;
};

void ApplyMatches(Tone3000AudioSearchState& st, const std::vector<t3::SimilarModel>& matches)
{
    st.results = matches;
    st.matchByToneId.clear();

    for (const auto& match : matches)
    {
        st.matchByToneId[match.tone.id] = match;
    }
}

void RunSimilarWithEmbedding(const std::shared_ptr<Tone3000AudioSearchState>& state, const Tone3000AudioPanelHost& host,
                             int seq)
{
    t3::SimilarRequest req;
    req.embedding = state->cachedEmbedding;
    req.limit = 20;
    req.gear = t3::MapTone2VecGearFilterToApi(state->gearFilter);
    req.verified = state->verifiedOnly;

    state->status = Tr("tone3000.findingClosestA2Captures");
    state->statusError = false;

    if (host.onStateChanged)
    {
        host.onStateChanged();
    }

    host.session.Tones().Tone3000FindSimilar(
        req, [weak = std::weak_ptr(state), alive = host.alive, notify = host.onStateChanged,
              seq](const std::vector<t3::SimilarModel>& matches, const std::string& error) {
            const auto st = weak.lock();

            if (!alive.lock() || !st || st->requestSeq != seq)
            {
                return;
            }

            st->busy = false;

            if (!error.empty())
            {
                st->status = error;
                st->statusError = true;
            }
            else
            {
                ApplyMatches(*st, matches);
                st->status = matches.empty() ? Tr("tone3000.noMatchingCapturesFoundFor")
                                             : Tr("tone3000.foundClosestA2Captures", {{"count", matches.size()}});
                st->statusError = false;
            }

            if (notify)
            {
                notify();
            }
        });
}

void RunAudioSearch(const std::shared_ptr<Tone3000AudioSearchState>& state, const Tone3000AudioPanelHost& host)
{
    if (!state || !state->source)
    {
        return;
    }

    const auto& src = *state->source;
    const double span = src.endSec - src.startSec;

    if (span < t3::kTone2VecMinSeconds - 0.01 || span > t3::kTone2VecMaxSeconds + 0.01)
    {
        state->status = Tr("tone3000.selectASnippetBetween2");
        state->statusError = true;

        if (host.onStateChanged)
        {
            host.onStateChanged();
        }

        return;
    }

    const int seq = ++state->requestSeq;
    state->busy = true;
    state->statusError = false;

    if (state->HasCachedEmbeddingForCurrentSnippet())
    {
        RunSimilarWithEmbedding(state, host, seq);
        return;
    }

    state->status = Tr("tone3000.preparing48KhzMonoWav");

    if (host.onStateChanged)
    {
        host.onStateChanged();
    }

    const auto sourceCopy = *state->source;
    const double startSec = sourceCopy.startSec;
    const double endSec = sourceCopy.endSec;
    const auto post = host.session.Poster();
    auto alive = host.alive;
    auto notify = host.onStateChanged;
    auto* tones = &host.session.Tones();
    const auto hostCopy = host;

    std::thread([weak = std::weak_ptr(state), alive, post, notify, tones, hostCopy, sourceCopy, startSec, endSec,
                 seq]() {
        std::string wavError;
        auto wavBytes = t3::BuildTone2VecSnippetWav(sourceCopy, startSec, endSec, wavError);

        post([weak, alive, notify, tones, hostCopy, sourceCopy, startSec, endSec, seq, wavBytes = std::move(wavBytes),
              wavError = std::move(wavError)]() mutable {
            const auto st = weak.lock();

            if (!alive.lock() || !st || st->requestSeq != seq)
            {
                return;
            }

            if (!wavError.empty() || wavBytes.empty())
            {
                st->busy = false;
                st->status = wavError.empty() ? Tr("tone3000.couldNotPrepareAudioSnippet") : wavError;
                st->statusError = true;

                if (notify)
                {
                    notify();
                }

                return;
            }

            tones->Tone3000EmbedAudioWav(
                wavBytes, sourceCopy.fileName,
                [weak, alive, notify, seq](const std::string& stage) {
                    const auto cur = weak.lock();

                    if (!alive.lock() || !cur || cur->requestSeq != seq)
                    {
                        return;
                    }

                    cur->status = stage == "uploading" ? Tr("tone3000.uploadingSnippetToTone3000")
                                                       : Tr("tone3000.analysingGuitarToneWithTone2vec");
                    cur->statusError = false;

                    if (notify)
                    {
                        notify();
                    }
                },
                [weak, alive, notify, hostCopy, sourceCopy, startSec, endSec,
                 seq](const std::optional<t3::AudioEmbedding>& embedded, const std::string& error) {
                    const auto cur = weak.lock();

                    if (!alive.lock() || !cur || cur->requestSeq != seq)
                    {
                        return;
                    }

                    if (!error.empty() || !embedded)
                    {
                        cur->busy = false;
                        cur->status = error.empty() ? Tr("tone3000.couldNotAnalyseAudioSnippet2") : error;
                        cur->statusError = true;

                        if (notify)
                        {
                            notify();
                        }

                        return;
                    }

                    cur->cachedPath = sourceCopy.path;
                    cur->cachedStartTenth = RoundTenth(startSec);
                    cur->cachedEndTenth = RoundTenth(endSec);
                    cur->cachedEmbedding = embedded->embedding;
                    RunSimilarWithEmbedding(cur, hostCopy, seq);
                });
        });
    }).detach();
}

void RunSimilarByModel(const std::shared_ptr<Tone3000AudioSearchState>& state, const Tone3000AudioPanelHost& host)
{
    if (!state || !state->similarTarget)
    {
        return;
    }

    const int seq = ++state->requestSeq;
    state->busy = true;
    state->status = Tr("tone3000.findingSimilarA2Captures");
    state->statusError = false;

    if (host.onStateChanged)
    {
        host.onStateChanged();
    }

    t3::SimilarRequest req;
    req.modelId = state->similarTarget->second.id;
    req.limit = 20;
    req.gear = t3::MapTone2VecGearFilterToApi(state->gearFilter);
    req.verified = state->verifiedOnly;

    host.session.Tones().Tone3000FindSimilar(
        req, [weak = std::weak_ptr(state), alive = host.alive, notify = host.onStateChanged,
              seq](const std::vector<t3::SimilarModel>& matches, const std::string& error) {
            const auto st = weak.lock();

            if (!alive.lock() || !st || st->requestSeq != seq)
            {
                return;
            }

            st->busy = false;

            if (!error.empty())
            {
                st->status = error;
                st->statusError = true;
            }
            else
            {
                ApplyMatches(*st, matches);
                st->status = matches.empty() ? Tr("tone3000.noMatchingCapturesFoundFor")
                                             : Tr("tone3000.foundSimilarA2Captures", {{"count", matches.size()}});
                st->statusError = false;
            }

            if (notify)
            {
                notify();
            }
        });
}

void RerunWithFiltersIfReady(const std::shared_ptr<Tone3000AudioSearchState>& state, const Tone3000AudioPanelHost& host)
{
    if (!state)
    {
        return;
    }

    // A search under way is replaced, its answer dropped (requestSeq), rather than the change
    // being lost. A snippet still being analysed needs nothing: the search that follows reads the
    // filters as they are then.
    if (state->similarTarget)
    {
        RunSimilarByModel(state, host);
    }
    else if (state->HasCachedEmbeddingForCurrentSnippet())
    {
        RunAudioSearch(state, host);
    }
}
} // namespace

bool Tone3000AudioSearchState::HasCachedEmbeddingForCurrentSnippet() const
{
    if (!source || cachedEmbedding.empty())
    {
        return false;
    }

    return cachedPath == source->path && cachedStartTenth == RoundTenth(source->startSec) &&
           cachedEndTenth == RoundTenth(source->endSec);
}

void Tone3000AudioSearchState::SetDefaultGear(const std::string& gearId)
{
    gearFilter = t3::Tone2VecGearFilterById(gearId).id;
}

void Tone3000AudioSearchState::ClearModelTarget()
{
    ++requestSeq; // the model's search, if still out, answers into nothing
    busy = false;
    similarTarget.reset();
    status.clear();
    statusError = false;
    results.clear();
    matchByToneId.clear();
}

bool OpensAudioFiles()
{
#if (defined(TARGET_OS_IPHONE) && TARGET_OS_IPHONE) || defined(__ANDROID__)
    return false;
#else
    return true;
#endif
}

bool OffersTone3000AudioMode(bool open)
{
    return open || OpensAudioFiles();
}

std::vector<std::pair<guitarfx::uiclient::Tone3000Mode, std::string>> OfferedTone3000Modes(
    guitarfx::uiclient::Tone3000Mode shown)
{
    using guitarfx::uiclient::Tone3000Mode;
    std::vector<std::pair<Tone3000Mode, std::string>> modes{{Tone3000Mode::Discover, Tr("tone3000.discover")},
                                                            {Tone3000Mode::Search, Tr("common.search")}};

    if (OffersTone3000AudioMode(shown == Tone3000Mode::Audio))
    {
        modes.emplace_back(Tone3000Mode::Audio, Tr("common.byAudio"));
    }

    modes.emplace_back(Tone3000Mode::Favourites, Tr("common.favourites"));
    return modes;
}

std::string Tone3000AudioEmptyText(const Tone3000AudioSearchState& state, std::string chooseFile)
{
    if (OpensAudioFiles())
    {
        return chooseFile;
    }

    // The panel above says what went wrong.
    return state.statusError ? std::string() : Tr("tone3000.noMatchingCapturesFoundFor");
}

void StartTone3000SimilarModelSearch(const std::shared_ptr<Tone3000AudioSearchState>& state,
                                     const Tone3000AudioPanelHost& host, const t3::Tone& tone, const t3::Model& model)
{
    if (!state)
    {
        return;
    }

    state->similarTarget = std::make_pair(tone, model);
    RunSimilarByModel(state, host);
}

float Tone3000AudioPanelHeight(const Tone3000AudioSearchState& state)
{
    const float statusH = state.status.empty() ? 0.0f : 22.0f;

    if (state.similarTarget)
    {
        return 104.0f + statusH;
    }

    if (state.source)
    {
        return 194.0f + statusH;
    }

    return 118.0f + statusH;
}

Ptr BuildTone3000AudioPanel(const std::shared_ptr<Tone3000AudioSearchState>& state, const Tone3000AudioPanelHost& host)
{
    const auto& theme = host.theme;
    auto& icons = host.icons;
    std::vector<Ptr> rows;
    // A phone held upright: what goes along a line elsewhere takes two, and the notes wrap.
    const bool narrow = host.width < 440.0f;
    const auto wrapped = [&](const char* text) {
        auto p = std::make_shared<Paragraph>(theme, text, host.width - 24.0f, 11.0f);
        p->Colour(theme.TextMuted());
        return Row({el::share(el::hold_any(p)), Stretch()});
    };

    const auto chooseFile = [state, host] {
        if (!host.pickAudioFile)
        {
            return;
        }

        host.pickAudioFile([weak = std::weak_ptr(state), alive = host.alive, post = host.session.Poster(),
                            notify = host.onStateChanged](const std::filesystem::path& path) {
            const auto st = weak.lock();

            if (!alive.lock() || !st)
            {
                return;
            }

            // Another file: the last one's results, and any search still out for it, go.
            const auto seq = ++st->requestSeq;
            st->busy = false;
            st->similarTarget.reset();
            st->results.clear();
            st->matchByToneId.clear();
            st->status = Tr("tone3000.decodingAudioFile");
            st->statusError = false;

            if (notify)
            {
                notify();
            }

            std::thread([weak, alive, post, notify, path, seq]() {
                std::string error;
                auto loaded = t3::LoadAudioFileForTone2Vec(path, error);

                post([weak, alive, notify, seq, loaded = std::move(loaded), error = std::move(error)]() mutable {
                    const auto cur = weak.lock();

                    if (!alive.lock() || !cur || cur->requestSeq != seq)
                    {
                        return;
                    }

                    if (!loaded)
                    {
                        cur->status = error.empty() ? Tr("tone3000.couldNotDecodeAudioFile2") : error;
                        cur->statusError = true;
                    }
                    else
                    {
                        cur->source = std::move(loaded);
                        cur->cachedEmbedding.clear();

                        if (cur->source->durationSec < t3::kTone2VecMinSeconds)
                        {
                            char buf[96];
                            std::snprintf(buf, sizeof(buf),
                                          "Clip is %.1f s \xE2\x80\x94 Tone3000 requires at least 2 seconds of audio.",
                                          cur->source->durationSec);
                            cur->status = buf;
                            cur->statusError = true;
                        }
                        else
                        {
                            cur->status.clear();
                            cur->statusError = false;
                        }
                    }

                    if (notify)
                    {
                        notify();
                    }
                });
            }).detach();
        });
    };

    if (state->similarTarget)
    {
        const auto& tone = state->similarTarget->first;
        const auto& model = state->similarTarget->second;
        const std::string title = tone.title.empty() ? Tr("common.tone") : tone.title;
        const std::string modelName = model.name.empty() ? model.id : model.name;

        auto eyebrow = std::make_shared<Text>(theme, TrUpper("tone3000.similarToA2Model"), 11.0f, Weight::SemiBold);
        eyebrow->Colour(theme.Accent()).Fixed(true);
        auto desc = std::make_shared<Text>(theme, title + " \xE2\x80\x94 " + modelName, 12.0f, Weight::SemiBold);
        desc->Colour(theme.Text());
        auto clearBtn = std::make_shared<IconButton>(theme, icons, "", IconButton::Look::Boxed);
        clearBtn->Size(164, 28).Label(Tr("tone3000.searchByAudioFile"), 11.0f);
        clearBtn->onClick = [state, host] {
            state->ClearModelTarget();

            if (host.onStateChanged)
            {
                host.onStateChanged();
            }
        };

        if (narrow)
        {
            rows.push_back(FixedHeight(18, eyebrow));
            rows.push_back(FixedHeight(20, desc));

            if (OpensAudioFiles())
            {
                rows.push_back(FixedHeight(32, Row({Middle(clearBtn), Stretch()})));
            }
        }
        else
        {
            std::vector<Ptr> banner{Middle(eyebrow), HGap(8), Middle(desc)};

            if (OpensAudioFiles())
            {
                banner.push_back(HGap(8));
                banner.push_back(Middle(clearBtn));
            }

            rows.push_back(FixedHeight(32, Row(banner)));
        }
    }
    else if (state->source)
    {
        const auto& src = *state->source;
        char rateBuf[32];
        std::snprintf(rateBuf, sizeof(rateBuf), "%.1f kHz", static_cast<double>(src.sampleRate) / 1000.0);
        const std::string chStr = src.channels == 1 ? "mono" : std::to_string(src.channels) + "ch";
        auto fileMeta = std::make_shared<Text>(
            theme, src.fileName + " \xC2\xB7 " + FormatTimeSec(src.durationSec) + " \xC2\xB7 " + rateBuf + " " + chStr,
            11.5f, Weight::SemiBold);
        fileMeta->Colour(theme.Text());

        auto changeBtn = std::make_shared<IconButton>(theme, icons, "", IconButton::Look::Boxed);
        changeBtn->Size(102, 26).Label(Tr("tone3000.changeFile"), 11.0f);
        changeBtn->onClick = chooseFile;
        rows.push_back(FixedHeight(28, Row({Middle(fileMeta), HGap(8), Middle(changeBtn)})));
        rows.push_back(VGap(6));

        auto wave = std::make_shared<AudioSnippetWave>(theme, state, [notify = host.onStateChanged](double, double) {
            if (notify)
            {
                notify();
            }
        });
        rows.push_back(FixedHeight(kWaveHeight, wave));
        rows.push_back(VGap(6));

        const double span = src.endSec - src.startSec;
        const bool validSpan = span >= t3::kTone2VecMinSeconds - 0.01 && span <= t3::kTone2VecMaxSeconds + 0.01;
        auto readout = std::make_shared<Text>(theme, FormatSnippetReadout(src.startSec, src.endSec), 11.5f,
                                              validSpan ? Weight::Regular : Weight::SemiBold);
        readout->Colour(validSpan ? theme.Text() : theme.Error()).Fixed(true);
        auto privacy = std::make_shared<Text>(theme, Tr("tone3000.dragHandles260S"), 11.0f);
        privacy->Colour(theme.TextMuted());

        if (narrow)
        {
            rows.push_back(FixedHeight(18, readout));
            rows.push_back(wrapped(Tr("tone3000.dragHandles260S")));
        }
        else
        {
            rows.push_back(FixedHeight(18, Row({Middle(readout), HGap(12), Middle(privacy)})));
        }
    }
    else
    {
        auto browseBtn = std::make_shared<IconButton>(theme, icons, "", IconButton::Look::Primary);
        browseBtn->Size(148, 30).Label(Tr("tone3000.chooseAudioFile"), 11.5f);
        browseBtn->onClick = chooseFile;
        auto hint = std::make_shared<Text>(theme, Tr("tone3000.wavAiffOrMp3Select"), 11.0f);
        hint->Colour(theme.TextMuted());

        if (narrow)
        {
            rows.push_back(FixedHeight(32, Row({Middle(browseBtn), Stretch()})));
            rows.push_back(VGap(6));
            rows.push_back(wrapped(Tr("tone3000.wavAiffOrMp3Select")));
            rows.push_back(VGap(4));
            rows.push_back(wrapped(Tr("tone3000.tone3000StoresUploadedSnippetsTo")));
        }
        else
        {
            rows.push_back(FixedHeight(32, Row({Middle(browseBtn), HGap(10), Middle(hint)})));
            rows.push_back(VGap(4));
            auto note = std::make_shared<Text>(theme, Tr("tone3000.tone3000StoresUploadedSnippetsTo"), 11.0f);
            note->Colour(theme.TextMuted());
            rows.push_back(FixedHeight(16, note));
        }
    }

    rows.push_back(VGap(8));

    // Filter & action row: Gear dropdown | Verified creators toggle | Find Matching Tones
    auto gearBtn = std::make_shared<IconButton>(theme, icons, "", IconButton::Look::Boxed);
    gearBtn->Size(156, 28).Label(t3::Tone2VecGearFilterById(state->gearFilter).label, 11.0f).Caret(true);
    gearBtn->AccessName(Tr("tone3000.gearFilter"));
    gearBtn->onClick = [state, host, g = gearBtn.get()] {
        if (!host.openDropdown)
        {
            return;
        }

        std::vector<MenuItem> items;

        for (const auto& entry : t3::Tone2VecGearFilters())
        {
            items.push_back(
                {entry.label, state->gearFilter == entry.id, false, [state, host, id = std::string(entry.id)] {
                     if (state->gearFilter != id)
                     {
                         state->gearFilter = id;

                         if (host.onStateChanged)
                         {
                             host.onStateChanged();
                         }

                         RerunWithFiltersIfReady(state, host);
                     }
                 }});
        }

        host.openDropdown(g->Bounds(), std::move(items), 176.0f);
    };

    auto verifiedBtn = std::make_shared<IconButton>(theme, icons, "", IconButton::Look::Boxed);
    verifiedBtn->Size(118, 28)
        .Label(state->verifiedOnly ? "\xE2\x9C\x93 Verified only" : Tr("tone3000.verifiedOnly"), 11.0f)
        .Lit(state->verifiedOnly);
    verifiedBtn->Tooltip(Tr("tone3000.limitResultsToVerifiedTone3000"));
    verifiedBtn->onClick = [state, host] {
        state->verifiedOnly = !state->verifiedOnly;

        if (host.onStateChanged)
        {
            host.onStateChanged();
        }

        RerunWithFiltersIfReady(state, host);
    };

    bool canSearch = false;
    std::string searchLabel = Tr("tone3000.findMatchingTones");

    if (state->similarTarget)
    {
        canSearch = !state->busy;
        searchLabel = state->busy ? Tr("common.searching") : Tr("tone3000.refreshSimilar");
    }
    else if (state->source)
    {
        const double span = state->source->endSec - state->source->startSec;
        canSearch = !state->busy && state->source->durationSec >= t3::kTone2VecMinSeconds &&
                    span >= t3::kTone2VecMinSeconds - 0.01 && span <= t3::kTone2VecMaxSeconds + 0.01;
        searchLabel = state->busy ? Tr("common.matching") : Tr("tone3000.findMatchingTones");
    }

    auto searchBtn = std::make_shared<IconButton>(theme, icons, "", IconButton::Look::Primary);
    searchBtn->Size(148, 28).Label(searchLabel, 11.5f).Disabled(!canSearch);
    searchBtn->onClick = [state, host] {
        if (state->similarTarget)
        {
            RunSimilarByModel(state, host);
        }
        else
        {
            RunAudioSearch(state, host);
        }
    };

    if (narrow)
    {
        rows.push_back(FixedHeight(30, Row({Middle(gearBtn), HGap(8), Middle(verifiedBtn), Stretch()})));
        rows.push_back(VGap(8));
        rows.push_back(FixedHeight(30, Row({Middle(searchBtn), Stretch()})));
    }
    else
    {
        rows.push_back(
            FixedHeight(30, Row({Middle(gearBtn), HGap(8), Middle(verifiedBtn), Stretch(), Middle(searchBtn)})));
    }

    if (!state->status.empty())
    {
        rows.push_back(VGap(6));
        auto statusText = std::make_shared<Text>(theme, state->status, 11.5f);
        statusText->Colour(state->statusError ? theme.Error() : theme.TextMuted());
        rows.push_back(FixedHeight(16, statusText));
    }

    return Over(Pad(12, 10, 12, 10, Col(rows)), el::share(Surface(theme.Card(), theme.Border(), 8.0f)));
}
} // namespace nanoq::ui
