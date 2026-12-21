#pragma once

#if defined(_WIN32)

#include <windows.h>
#include <wrl.h>
#include <WebView2.h>
#include <WebView2EnvironmentOptions.h>

#include <nlohmann/json.hpp>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <functional>
#include <memory>
#include <string>
#include <vector>

namespace soundshed
{

/// Shared Win32 WebView2 alphaTab tablature host used by both the standalone RuneBridge
/// and the embedded JUCE RuneUiEditor host.
class Win32PracticeTabWebView
{
  public:
    using MessageFn = std::function<void(const std::string&)>;

    /// Locates the directory containing `alphaTab.min.js` (and `font/Bravura.woff2`)
    /// relative to a Rune `assetRoot` (either `resources/ui`, `resources`, or `core/ui`).
    static std::filesystem::path FindAlphaTabDir(const std::filesystem::path& assetRoot)
    {
        std::error_code ec;
        std::vector<std::filesystem::path> candidates;

        if (!assetRoot.empty())
        {
            candidates.push_back(assetRoot / "dist" / "vendor" / "alphatab");
            candidates.push_back(assetRoot / "ui" / "dist" / "vendor" / "alphatab");
            candidates.push_back(assetRoot / "alphatab");
            candidates.push_back(assetRoot / "ui" / "alphatab");
            candidates.push_back(assetRoot / "node_modules" / "@coderline" / "alphatab" / "dist");
            if (assetRoot.has_parent_path())
            {
                const auto parent = assetRoot.parent_path();
                candidates.push_back(parent / "ui" / "dist" / "vendor" / "alphatab");
                candidates.push_back(parent / "core" / "ui" / "dist" / "vendor" / "alphatab");
                candidates.push_back(parent / "ui" / "alphatab");
            }
        }

        for (const auto& dir : candidates)
        {
            if (std::filesystem::is_regular_file(dir / "alphaTab.min.js", ec))
            {
                return dir;
            }
        }

        return {};
    }

    Win32PracticeTabWebView(HWND parent, const std::filesystem::path& dataFolder,
                            const std::filesystem::path& alphaTabDir, MessageFn onMessage, bool initCom = false)
        : mParent(parent), mAlphaTabDir(alphaTabDir), mOnMessage(std::move(onMessage))
    {
        using Microsoft::WRL::Callback;

        if (mParent != nullptr)
        {
            SetWindowLongPtrW(mParent, GWL_STYLE, GetWindowLongPtrW(mParent, GWL_STYLE) | WS_CLIPCHILDREN);
        }

        if (initCom)
        {
            const HRESULT co = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
            mUninit = (co == S_OK || co == S_FALSE);
        }

        if (mAlphaTabDir.empty())
        {
            NotifyUnavailable();
            return;
        }

        auto opts = Microsoft::WRL::Make<CoreWebView2EnvironmentOptions>();
        std::error_code ec;
        std::filesystem::create_directories(dataFolder, ec);

        auto alive = mAlive;
        const HRESULT hr = CreateCoreWebView2EnvironmentWithOptions(
            nullptr, dataFolder.wstring().c_str(), opts.Get(),
            Callback<ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler>(
                [this, alive](HRESULT res, ICoreWebView2Environment* env) -> HRESULT {
                    if (!alive->load(std::memory_order_acquire) || mParent == nullptr || !IsWindow(mParent))
                    {
                        return S_OK;
                    }
                    if (FAILED(res) || env == nullptr)
                    {
                        NotifyUnavailable();
                        return S_OK;
                    }
                    env->CreateCoreWebView2Controller(
                        mParent,
                        Callback<ICoreWebView2CreateCoreWebView2ControllerCompletedHandler>(
                            [this, alive](HRESULT made, ICoreWebView2Controller* ctrl) -> HRESULT {
                                if (!alive->load(std::memory_order_acquire) || mParent == nullptr || !IsWindow(mParent))
                                {
                                    if (ctrl != nullptr)
                                    {
                                        ctrl->Close();
                                    }
                                    return S_OK;
                                }
                                if (FAILED(made) || ctrl == nullptr)
                                {
                                    NotifyUnavailable();
                                    return S_OK;
                                }
                                mController = ctrl;
                                mController->get_CoreWebView2(&mWebView);
                                if (mWebView == nullptr)
                                {
                                    NotifyUnavailable();
                                    return S_OK;
                                }

                                Microsoft::WRL::ComPtr<ICoreWebView2Settings> settings;
                                if (SUCCEEDED(mWebView->get_Settings(&settings)) && settings != nullptr)
                                {
                                    settings->put_AreDefaultContextMenusEnabled(FALSE);
                                    settings->put_AreDevToolsEnabled(FALSE);
                                    settings->put_IsStatusBarEnabled(FALSE);
                                    settings->put_IsZoomControlEnabled(FALSE);
                                }

                                Microsoft::WRL::ComPtr<ICoreWebView2Controller2> ctrl2;
                                if (SUCCEEDED(mController.As(&ctrl2)) && ctrl2 != nullptr)
                                {
                                    ctrl2->put_DefaultBackgroundColor(COREWEBVIEW2_COLOR{255, 253, 253, 251});
                                }

                                Microsoft::WRL::ComPtr<ICoreWebView2_3> view3;
                                if (SUCCEEDED(mWebView.As(&view3)) && view3 != nullptr)
                                {
                                    view3->SetVirtualHostNameToFolderMapping(
                                        L"rune-alphatab.local", mAlphaTabDir.wstring().c_str(),
                                        COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW);
                                }

                                if (SUCCEEDED(mWebView->add_WebMessageReceived(
                                        Callback<ICoreWebView2WebMessageReceivedEventHandler>(
                                            [this, alive](ICoreWebView2*,
                                                          ICoreWebView2WebMessageReceivedEventArgs* args) -> HRESULT {
                                                if (!alive->load(std::memory_order_acquire))
                                                {
                                                    return S_OK;
                                                }
                                                LPWSTR raw = nullptr;
                                                if (SUCCEEDED(args->TryGetWebMessageAsString(&raw)) && raw != nullptr)
                                                {
                                                    const std::string msg = WideToUtf8(raw);
                                                    CoTaskMemFree(raw);
                                                    HandleJsMessage(msg);
                                                }
                                                return S_OK;
                                            })
                                            .Get(),
                                        &mWebMsgToken)))
                                {
                                    mHasWebMsgToken = true;
                                }

                                ApplyBounds();
                                mWebView->NavigateToString(Utf8ToWide(BuildViewerHtml()).c_str());
                                return S_OK;
                            })
                            .Get());
                    return S_OK;
                })
                .Get());
        if (FAILED(hr))
        {
            NotifyUnavailable();
        }
    }

    ~Win32PracticeTabWebView()
    {
        mAlive->store(false, std::memory_order_release);
        if (mWebView != nullptr && mHasWebMsgToken)
        {
            mWebView->remove_WebMessageReceived(mWebMsgToken);
            mHasWebMsgToken = false;
        }
        if (mController != nullptr)
        {
            mController->Close();
            mController.Reset();
        }
        mWebView.Reset();
        if (mUninit)
        {
            CoUninitialize();
        }
    }

    void HandleCommand(const nlohmann::json& cmd)
    {
        const std::string action = cmd.value("action", std::string{});
        if (action == "bounds")
        {
            mX = cmd.value("x", 0.0f);
            mY = cmd.value("y", 0.0f);
            mW = cmd.value("w", 0.0f);
            mH = cmd.value("h", 0.0f);
            mVisible = cmd.value("visible", false) && mW >= 40.0f && mH >= 40.0f;
            ApplyBounds();
        }
        else if (action == "load")
        {
            mPendingGen = cmd.value("generation", static_cast<uint64_t>(0));
            mPendingData = cmd.value("data", std::string{});
            mPendingTrackIdx = cmd.value("trackIdx", 0);
            mPendingStaves = cmd.value("staves", std::string("tab"));
            PushPendingScore();
        }
        else if (action == "setTrack")
        {
            mPendingTrackIdx = cmd.value("trackIdx", 0);
            if (mPageReady && mLoadedGen != 0)
            {
                EvalJs("window.__tabSetTrack(" + std::to_string(mPendingTrackIdx) + ");");
            }
        }
        else if (action == "setStaves")
        {
            mPendingStaves = cmd.value("staves", std::string("tab"));
            if (mPageReady && mLoadedGen != 0)
            {
                EvalJs("window.__tabSetStaves(" + nlohmann::json(mPendingStaves).dump() + ");");
            }
        }
        else if (action == "tick")
        {
            if (mPageReady && mLoadedGen != 0)
            {
                const int64_t ms = cmd.value("ms", static_cast<int64_t>(0));
                const bool playing = cmd.value("playing", false);
                const int64_t durMs = cmd.value("durationMs", static_cast<int64_t>(0));
                EvalJs("window.__tabTick(" + std::to_string(ms) + "," + (playing ? "true" : "false") + "," +
                       std::to_string(durMs) + ");");
            }
        }
        else if (action == "clear")
        {
            mPendingData.clear();
            mPendingGen = 0;
            mLoadedGen = 0;
            mVisible = false;
            ApplyBounds();
            if (mPageReady)
            {
                EvalJs("window.__tabClear();");
            }
        }
    }

  private:
    static std::wstring Utf8ToWide(const std::string& s)
    {
        if (s.empty())
        {
            return {};
        }
        const int n = MultiByteToWideChar(CP_UTF8, 0, s.data(), static_cast<int>(s.size()), nullptr, 0);
        if (n <= 0)
        {
            return {};
        }
        std::wstring out(static_cast<size_t>(n), L'\0');
        MultiByteToWideChar(CP_UTF8, 0, s.data(), static_cast<int>(s.size()), out.data(), n);
        return out;
    }

    static std::string WideToUtf8(const std::wstring& w)
    {
        if (w.empty())
        {
            return {};
        }
        const int n = WideCharToMultiByte(CP_UTF8, 0, w.data(), static_cast<int>(w.size()), nullptr, 0, nullptr, nullptr);
        if (n <= 0)
        {
            return {};
        }
        std::string out(static_cast<size_t>(n), '\0');
        WideCharToMultiByte(CP_UTF8, 0, w.data(), static_cast<int>(w.size()), out.data(), n, nullptr, nullptr);
        return out;
    }

    void NotifyUnavailable()
    {
        if (mOnMessage)
        {
            mOnMessage(nlohmann::json{{"type", "runePracticeTabEvent"}, {"event", "unavailable"}}.dump());
        }
    }

    void HandleJsMessage(const std::string& raw)
    {
        const auto parsed = nlohmann::json::parse(raw, nullptr, false);
        if (!parsed.is_object())
        {
            return;
        }
        const std::string kind = parsed.value("type", std::string{});
        if (kind == "ready")
        {
            mPageReady = true;
            mLoadedGen = 0;
            PushPendingScore();
            return;
        }
        if (!mOnMessage)
        {
            return;
        }
        if (kind == "tracks")
        {
            nlohmann::json out = {{"type", "runePracticeTabEvent"}, {"event", "tracks"}};
            if (parsed.contains("tracks") && parsed["tracks"].is_array())
            {
                out["tracks"] = parsed["tracks"];
            }
            else
            {
                out["tracks"] = nlohmann::json::array();
            }
            mOnMessage(out.dump());
        }
        else if (kind == "seek")
        {
            const double ms = parsed.value("ms", -1.0);
            if (ms >= 0.0 && std::isfinite(ms))
            {
                mOnMessage(nlohmann::json{{"type", "runePracticeTabEvent"}, {"event", "seek"}, {"ms", ms}}.dump());
            }
        }
        else if (kind == "error")
        {
            mOnMessage(nlohmann::json{
                {"type", "runePracticeTabEvent"},
                {"event", "error"},
                {"message", parsed.value("message", std::string{})},
            }
                           .dump());
        }
    }

    void EvalJs(const std::string& script)
    {
        if (mWebView != nullptr && !script.empty())
        {
            mWebView->ExecuteScript(Utf8ToWide(script).c_str(), nullptr);
        }
    }

    void PushPendingScore()
    {
        if (!mPageReady || mPendingData.empty() || mPendingGen == 0 || mPendingGen == mLoadedGen)
        {
            return;
        }
        mLoadedGen = mPendingGen;
        const std::string js = "window.__tabLoad(" + nlohmann::json(mPendingData).dump() + "," +
                               std::to_string(mPendingTrackIdx) + "," + nlohmann::json(mPendingStaves).dump() + ");";
        EvalJs(js);
    }

    void ApplyBounds()
    {
        if (mController == nullptr || mParent == nullptr || !IsWindow(mParent))
        {
            return;
        }
        const float dpi = static_cast<float>(GetDpiForWindow(mParent)) / 96.0f;
        const float scale = dpi > 0.5f ? dpi : 1.0f;
        RECT bounds{};
        bounds.left = static_cast<LONG>(std::lround(mX * scale));
        bounds.top = static_cast<LONG>(std::lround(mY * scale));
        bounds.right = static_cast<LONG>(std::lround((mX + std::max(1.0f, mW)) * scale));
        bounds.bottom = static_cast<LONG>(std::lround((mY + std::max(1.0f, mH)) * scale));
        mController->put_Bounds(bounds);
        mController->put_IsVisible(mVisible ? TRUE : FALSE);
    }

    static std::string BuildViewerHtml()
    {
        return R"HTML(<!doctype html>
<html>
<head>
<meta charset="utf-8">
<style>
  html, body { margin: 0; padding: 0; background: #fdfdfb; color: #1b2230; font-family: system-ui, -apple-system, sans-serif; height: 100%; overflow: hidden; }
  #viewport { position: relative; width: 100%; height: 100%; overflow: auto; }
  #surface { position: relative; min-height: 100%; padding: 6px; box-sizing: border-box; }
  #status { padding: 18px; text-align: center; font-size: 13px; color: #566074; }
  .at-cursor-bar { background: rgba(255, 196, 64, 0.22); }
  .at-cursor-beat { width: 3px; background: rgba(64, 120, 220, 0.78); }
  .at-highlight * { fill: #2a62c9; stroke: #2a62c9; }
</style>
<script src="https://rune-alphatab.local/alphaTab.min.js"></script>
</head>
<body>
<div id="viewport">
  <div id="status">Loading tablature…</div>
  <div id="surface"></div>
</div>
<script>
(function() {
  const assetBase = 'https://rune-alphatab.local/';
  function post(obj) {
    if (window.chrome && window.chrome.webview) {
      window.chrome.webview.postMessage(JSON.stringify(obj));
    }
  }

  let api = null;
  let scoreLoaded = false;
  let gestureUntil = 0;
  let refDurationMs = 0;
  let refPlaying = false;
  let refPositionMs = 0;

  function staveProfile(mode) {
    if (mode === 'score') return alphaTab.StaveProfile.Score;
    if (mode === 'scoretab') return alphaTab.StaveProfile.ScoreTab;
    return alphaTab.StaveProfile.Tab;
  }

  function externalOutput() {
    return (api && api.player && api.player.output) ? api.player.output : null;
  }

  const mediaHandler = {
    get backingTrackDuration() { return refDurationMs; },
    get playbackRate() { return 1; },
    set playbackRate(_v) {},
    get masterVolume() { return 1; },
    set masterVolume(_v) {},
    seekTo(time) {
      if (performance.now() < gestureUntil && typeof time === 'number' && isFinite(time)) {
        post({ type: 'seek', ms: time });
      }
    },
    play() {},
    pause() {},
  };

  function ensureApi(staves) {
    if (api) return api;
    const viewport = document.getElementById('viewport');
    const surface = document.getElementById('surface');
    surface.addEventListener('pointerdown', function() {
      gestureUntil = performance.now() + 1500;
    });
    const settings = {
      core: {
        useWorkers: false,
        smuflFontSources: new Map([
          [alphaTab.FontFileFormat.Woff2, assetBase + 'font/Bravura.woff2'],
          [alphaTab.FontFileFormat.Woff, assetBase + 'font/Bravura.woff'],
        ]),
        logLevel: alphaTab.LogLevel.Warning,
        includeNoteBounds: false,
      },
      display: {
        layoutMode: alphaTab.LayoutMode.Page,
        staveProfile: staveProfile(staves || 'tab'),
        scale: 0.9,
      },
      player: {
        playerMode: alphaTab.PlayerMode.EnabledExternalMedia,
        enableCursor: true,
        enableAnimatedBeatCursor: true,
        enableUserInteraction: true,
        enablePlaybackRangeSelection: false,
        scrollElement: viewport,
        scrollMode: alphaTab.ScrollMode.Continuous,
      },
    };
    api = new alphaTab.AlphaTabApi(surface, settings);
    api.scoreLoaded.on(function(score) {
      scoreLoaded = true;
      document.getElementById('status').style.display = 'none';
      const tracks = (score.tracks || []).map(function(t, i) { return t.name || ('Track ' + (i + 1)); });
      post({ type: 'tracks', tracks: tracks });
    });
    api.playerReady.on(function() {
      const out = externalOutput();
      if (out) {
        out.handler = mediaHandler;
        out.updatePosition(refPositionMs);
      }
    });
    api.beatMouseDown.on(function(beat) {
      gestureUntil = performance.now() + 1500;
      if (!api || !api.tickCache || !beat) return;
      try {
        const lookup = api.tickCache.findBeat(new Set(api.tracks.map(function(t) { return t.index; })), beat.absolutePlaybackStart);
        if (lookup && typeof lookup.start === 'number' && isFinite(lookup.start)) {
          post({ type: 'seek', ms: lookup.start });
        }
      } catch (e) {}
    });
    api.error.on(function(err) {
      const msg = (err && err.message) ? err.message : String(err || 'Unable to render tablature.');
      document.getElementById('status').style.display = 'block';
      document.getElementById('status').textContent = 'Unable to render tablature: ' + msg;
      post({ type: 'error', message: msg });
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
      post({ type: 'error', message: String(e) });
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

  window.__tabTick = function(ms, playing, durMs) {
    refPositionMs = ms || 0;
    refDurationMs = durMs || 0;
    if (!api || !scoreLoaded) return;
    try {
      const playingNow = !!playing;
      if (playingNow !== refPlaying) {
        refPlaying = playingNow;
        if (playingNow && api.playerState !== alphaTab.synth.PlayerState.Playing) {
          api.play();
        } else if (!playingNow && api.playerState === alphaTab.synth.PlayerState.Playing) {
          api.pause();
        }
      }
      const out = externalOutput();
      if (out && typeof out.updatePosition === 'function') {
        out.updatePosition(refPositionMs);
      }
    } catch (e) {}
  };

  window.__tabClear = function() {
    scoreLoaded = false;
    refPlaying = false;
    document.getElementById('status').style.display = 'block';
    document.getElementById('status').textContent = 'Loading tablature…';
    if (api) {
      try { api.pause(); } catch (e) {}
      const surface = document.getElementById('surface');
      if (surface) surface.innerHTML = '';
      api.destroy();
      api = null;
    }
  };

  post({ type: 'ready' });
})();
</script>
</body>
</html>)HTML";
    }

    HWND mParent = nullptr;
    std::filesystem::path mAlphaTabDir;
    MessageFn mOnMessage;
    bool mUninit = false;
    bool mPageReady = false;
    std::shared_ptr<std::atomic<bool>> mAlive = std::make_shared<std::atomic<bool>>(true);
    Microsoft::WRL::ComPtr<ICoreWebView2Controller> mController;
    Microsoft::WRL::ComPtr<ICoreWebView2> mWebView;
    EventRegistrationToken mWebMsgToken{};
    bool mHasWebMsgToken = false;

    float mX = 0.0f;
    float mY = 0.0f;
    float mW = 0.0f;
    float mH = 0.0f;
    bool mVisible = false;

    uint64_t mPendingGen = 0;
    uint64_t mLoadedGen = 0;
    std::string mPendingData;
    int mPendingTrackIdx = 0;
    std::string mPendingStaves = "tab";
};

} // namespace soundshed

#endif
