#include "RuneUiImpl.h"

#include "../PluginProcessorAdapter.h"
#include "util/Base64.h"
#include "util/FileSystem.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cstring>
#include <optional>
#include <vector>

#if JUCE_WINDOWS && defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2

std::filesystem::path RuneUiEditor::Impl::webViewDataDir(const char* subfolder) const
{
    if (processor != nullptr)
    {
        const auto userData = processor->GetUserDataPath();

        if (!userData.empty())
        {
            return userData / "RuneWebView2" / subfolder;
        }
    }

    const auto fallback = juce::File::getSpecialLocation(juce::File::userApplicationDataDirectory)
                              .getChildFile("Soundshed Guitar")
                              .getChildFile("RuneWebView2")
                              .getChildFile(subfolder);
    return guitarfx::util::PathFromUtf8(fallback.getFullPathName().toStdString());
}

void RuneUiEditor::Impl::updateYouTubePlayer(const std::string& url, float x, float y, float w, float h, bool visible)
{
    if (!ytPlayer)
    {
        if (url.empty() || childHwnd == nullptr)
        {
            return;
        }

        ytPlayer = std::make_unique<soundshed::Win32YouTubeWebView>(
            childHwnd, webViewDataDir("youtube"),
            [](const std::string& u) {
                if (u.rfind("https://", 0) == 0 || u.rfind("http://", 0) == 0)
                {
                    juce::URL(juce::String::fromUTF8(u.c_str())).launchInDefaultBrowser();
                }
            },
            false);
    }

    ytPlayer->Update(url, x, y, w, h, visible);
}

void RuneUiEditor::Impl::handlePracticeTab(const nlohmann::json& cmd)
{
    const std::string action = cmd.value("action", std::string{});

    if (!practiceTab)
    {
        if (action == "clear" || (action == "bounds" && !cmd.value("visible", false)) || childHwnd == nullptr)
        {
            return;
        }

        auto alphaTabDir = soundshed::Win32PracticeTabWebView::FindAlphaTabDir(
            processor != nullptr ? processor->GetBundledAssetsPath() : std::filesystem::path{});

        if (alphaTabDir.empty())
        {
            const auto exeDir = juce::File::getSpecialLocation(juce::File::currentExecutableFile)
                                    .getParentDirectory()
                                    .getChildFile("resources");
            alphaTabDir = soundshed::Win32PracticeTabWebView::FindAlphaTabDir(
                guitarfx::util::PathFromUtf8(exeDir.getFullPathName().toStdString()));
        }

        auto aliveFlag = alive;
        practiceTab = std::make_unique<soundshed::Win32PracticeTabWebView>(
            childHwnd, webViewDataDir("practicetab"), alphaTabDir,
            [this, aliveFlag](const std::string& msg) {
                if (aliveFlag->load(std::memory_order_acquire) && runeInst != nullptr && api.pushMessage != nullptr)
                {
                    api.pushMessage(runeInst, msg.c_str());
                    cbWakeHost(this);
                }
            },
            false);
    }

    practiceTab->HandleCommand(cmd);
}

#endif

void RuneUiEditor::Impl::cbSendToEngine(void* ud, const char* jsonUtf8)
{
    try
    {
        auto* self = static_cast<Impl*>(ud);

        if (self == nullptr || jsonUtf8 == nullptr || self->processor == nullptr)
        {
            return;
        }

        // Intercept host-only Rune YouTube WebView overlay sync messages before forwarding to the engine.
        if (std::strstr(jsonUtf8, "\"runeYouTubePlayer\"") != nullptr)
        {
#if JUCE_WINDOWS && defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2

            if (auto parsed = nlohmann::json::parse(jsonUtf8, nullptr, false);
                parsed.is_object() && parsed.value("type", "") == "runeYouTubePlayer")
            {
                const std::string url = parsed.value("url", "");
                const float x = parsed.value("x", 0.0f);
                const float y = parsed.value("y", 0.0f);
                const float w = parsed.value("w", 360.0f);
                const float h = parsed.value("h", 202.0f);
                const bool visible = parsed.value("visible", false);
                auto aliveFlag = self->alive;
                juce::MessageManager::callAsync([self, aliveFlag, url, x, y, w, h, visible] {
                    if (aliveFlag->load(std::memory_order_acquire))
                    {
                        self->updateYouTubePlayer(url, x, y, w, h, visible);
                    }
                });
            }

#endif
            // Elsewhere the UI opens the video in the browser instead of asking for the player.
            return;
        }

        // Intercept host-only Rune alphaTab WebView overlay commands before forwarding to the engine.
        if (std::strstr(jsonUtf8, "\"runePracticeTab\"") != nullptr)
        {
            if (auto parsed = nlohmann::json::parse(jsonUtf8, nullptr, false);
                parsed.is_object() && parsed.value("type", "") == "runePracticeTab")
            {
                auto aliveFlag = self->alive;
#if JUCE_WINDOWS && defined(JUCE_USE_WIN_WEBVIEW2) && JUCE_USE_WIN_WEBVIEW2
                juce::MessageManager::callAsync([self, aliveFlag, cmd = std::move(parsed)] {
                    if (aliveFlag->load(std::memory_order_acquire))
                    {
                        self->handlePracticeTab(cmd);
                    }
                });
#else

                if (parsed.value("action", "") == "load")
                {
                    juce::MessageManager::callAsync([self, aliveFlag] {
                        if (aliveFlag->load(std::memory_order_acquire) && self->runeInst != nullptr &&
                            self->api.pushMessage != nullptr)
                        {
                            self->api.pushMessage(self->runeInst,
                                                  R"({"type":"runePracticeTabEvent","event":"unavailable"})");
                            cbWakeHost(self);
                        }
                    });
                }

#endif
            }

            return;
        }

        if (self->bufferingStartupToEngine)
        {
            self->startupToEngineMessages.emplace_back(jsonUtf8);
            return;
        }

        juce::String msg = juce::String::fromUTF8(jsonUtf8);
        juce::MessageManager::callAsync(
            [proc = juce::WeakReference<PluginProcessorAdapter>(self->processor), msg = std::move(msg)] {
                if (auto* p = proc.get())
                {
                    p->handleWebMessage(msg);
                }
            });
    }
    catch (...)
    {
    }
}

void RuneUiEditor::Impl::cbHttpRequest(void* ud, const char* requestId, const char* method, const char* url,
                                       const char* headersJson, const uint8_t* body, int32_t bodyLen, int32_t asBinary)
{
    try
    {
        auto* self = static_cast<Impl*>(ud);

        if (self == nullptr || !self->httpWorkers || requestId == nullptr || url == nullptr)
        {
            return;
        }

        guitarfx::net::HttpRequest req;
        req.method = method != nullptr ? method : "GET";
        req.url = url;

        if (headersJson != nullptr && *headersJson != '\0')
        {
            if (auto parsed = nlohmann::json::parse(headersJson, nullptr, false); parsed.is_object())
            {
                for (const auto& [k, v] : parsed.items())
                {
                    if (v.is_string())
                    {
                        req.headers.emplace_back(k, v.get<std::string>());
                    }
                }
            }
        }

        if (body != nullptr && bodyLen > 0)
        {
            req.body.assign(reinterpret_cast<const char*>(body), static_cast<size_t>(bodyLen));
        }

        if (req.method == "PUT")
        {
            req.timeoutMs = 60000;
        }

        const std::string rid = requestId;
        const bool binary = asBinary != 0;
        auto aliveFlag = self->alive;
        auto* implPtr = self;
        // The pool itself, not the member: destroying it clears the member while a job still runs.
        auto* workers = self->httpWorkers.get();

        workers->Run([implPtr, workers, aliveFlag, req = std::move(req), rid, binary] {
            if (!aliveFlag->load(std::memory_order_acquire))
            {
                return;
            }

            const auto res = workers->Perform(req);

            if (!aliveFlag->load(std::memory_order_acquire))
            {
                return;
            }

            nlohmann::json msg = {
                {"type", "runeHttpResponse"},
                {"requestId", rid},
                {"status", res.status},
                {"contentType", res.Header("content-type")},
                {"sessionId",
                 soundshed::rune_host::isToneSharingSessionRequest(rid) ? res.Header("x-session-id") : std::string{}},
                {"contentDisposition", res.Header("content-disposition")},
                {"error", res.error},
                {"cancelled", res.cancelled},
            };

            if (binary)
            {
                std::vector<uint8_t> bytes(res.body.begin(), res.body.end());
                msg["bodyBase64"] = guitarfx::util::EncodeBase64(bytes);
            }
            else
            {
                msg["bodyText"] = res.body;
            }

            // Replacing bad bytes: a page from a proxy can be in any encoding, and dump() throws on
            // text that is not UTF-8.
            std::string dumped = msg.dump(-1, ' ', false, nlohmann::json::error_handler_t::replace);
            juce::MessageManager::callAsync([implPtr, aliveFlag, dumped = std::move(dumped)] {
                if (aliveFlag->load(std::memory_order_acquire) && implPtr->runeInst != nullptr)
                {
                    implPtr->api.pushMessage(implPtr->runeInst, dumped.c_str());

                    if (implPtr->owner != nullptr)
                    {
                        implPtr->owner->requestFrame();
                    }
                }
            });
        });
    }
    catch (...)
    {
    }
}

void RuneUiEditor::Impl::cbOpenUrl(void* /*ud*/, const char* urlUtf8)
{
    try
    {
        if (urlUtf8 == nullptr)
        {
            return;
        }

        const auto url = juce::String::fromUTF8(urlUtf8);

        if (url.startsWith("https://") || url.startsWith("http://"))
        {
            juce::MessageManager::callAsync([url] { juce::URL(url).launchInDefaultBrowser(); });
        }
    }
    catch (...)
    {
    }
}

int32_t RuneUiEditor::Impl::cbResolveLayoutImage(void* ud, const char* imageId, char* outBuf, int32_t outCap)
{
    try
    {
        auto* self = static_cast<Impl*>(ud);

        if (self == nullptr || self->processor == nullptr || imageId == nullptr || outBuf == nullptr || outCap <= 1)
        {
            return 0;
        }

        std::optional<std::filesystem::path> resolved;
        const std::string idStr(imageId);

        if (idStr.rfind("ui-backgrounds/", 0) == 0)
        {
            const std::string fileName = idStr.substr(std::strlen("ui-backgrounds/"));

            if (!fileName.empty() && fileName.find('/') == std::string::npos &&
                fileName.find('\\') == std::string::npos && fileName.find("..") == std::string::npos)
            {
                const auto p = guitarfx::FileSystem{}.ResolveDataV1Directory() / "ui-backgrounds" / fileName;
                std::error_code ec;

                if (std::filesystem::is_regular_file(p, ec))
                {
                    resolved = p;
                }
            }
        }
        else
        {
            resolved = self->processor->getController().ResolveLayoutImageFile(imageId);
        }

        if (!resolved)
        {
            return 0;
        }

        const auto utf8 = guitarfx::util::PathToUtf8(*resolved);
        const auto copyLen = std::min<size_t>(utf8.size(), static_cast<size_t>(outCap - 1));
        std::memcpy(outBuf, utf8.data(), copyLen);
        outBuf[copyLen] = '\0';
        return static_cast<int32_t>(utf8.size());
    }
    catch (...)
    {
        return 0;
    }
}

void RuneUiEditor::Impl::cbWakeHost(void* ud)
{
    try
    {
        auto* self = static_cast<Impl*>(ud);

        if (self == nullptr || !self->alive->load(std::memory_order_acquire))
        {
            return;
        }

        self->frameDue.store(true, std::memory_order_release);

        if (self->wakePending.exchange(true, std::memory_order_acq_rel))
        {
            return;
        }

        auto aliveFlag = self->alive;
        const bool posted = juce::MessageManager::callAsync([self, aliveFlag] {
            if (!aliveFlag->load(std::memory_order_acquire))
            {
                return;
            }

            self->wakePending.store(false, std::memory_order_release);

            // A click or key may have drawn it since.
            if (self->owner != nullptr && self->frameDue.load(std::memory_order_acquire))
            {
                self->owner->requestFrame();
            }
        });

        if (!posted)
        {
            // The next refresh draws it instead.
            self->wakePending.store(false, std::memory_order_release);
        }
    }
    catch (...)
    {
    }
}
