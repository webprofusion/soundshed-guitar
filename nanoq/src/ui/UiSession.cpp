#include "ui/UiSession.h"

#include "ui/Drawn.h"
#include "ui/debug/DevCommands.h"

#include <chrono>

namespace nanoq::ui
{
namespace
{
constexpr auto kPumpInterval = std::chrono::milliseconds(16);
}

UiSession::UiSession(UiLink& link, cycfi::elements::view& view)
    : mLink(link), mView(view), mClient([&link](const std::string& json) { link.SendRequest(json); })
{
    mLink.SetViewAttached(true);

    // Tells the engine a UI is showing, which is what turns the meter and diagnostics feeds on.
    mLink.SendRequest(R"({"type":"uiVisibility","visible":true})");

    guitarfx::uiclient::ToneService::Host host;
    host.post = Poster();
    host.toast = [this](const std::string& title, const std::string& detail, bool isError) {
        if (onToast)
        {
            onToast(title, detail, isError);
        }
    };
    host.needTone3000Key = [this](std::function<void()> proceed, std::function<void()> cancel) {
        if (onNeedTone3000Key)
        {
            onNeedTone3000Key(std::move(proceed), std::move(cancel));
        }
        else
        {
            proceed();
        }
    };
    host.offerMissingModels = [this](const std::string& title, const std::string& question,
                                     std::function<void()> download) {
        if (onOfferMissingModels)
        {
            onOfferMissingModels(title, question, std::move(download));
        }
    };
    auto transport = mLink.MakeHttpTransport();

    if (!transport)
    {
        transport = guitarfx::net::MakePlatformTransport();
    }

    mTones =
        std::make_unique<guitarfx::uiclient::ToneService>(mClient, mCommands, std::move(host), std::move(transport));

    if (mDriver)
    {
        mDriver->onSetting = [this](const std::string& key, const std::string& json) {
            const auto value = nlohmann::json::parse(json, nullptr, false);

            if (!value.is_discarded())
            {
                mCommands.SetSetting(key, value);
            }
        };
        mDriver->onCommand = [this](const std::string& line) {
            // `send <json>`: any engine message as it is, for a test to set up what no control
            // reaches (a preset loaded from JSON).
            if (line.rfind("send ", 0) == 0)
            {
                auto message = nlohmann::json::parse(line.substr(5), nullptr, false);

                if (message.is_object() && message.contains("type") && message["type"].is_string())
                {
                    const auto type = message["type"].get<std::string>();
                    message.erase("type");
                    mClient.Send(type, std::move(message));
                }

                return;
            }

            RunDevCommand(mClient.State(), mCommands, line);
        };
    }

    mClient.Start();
    Schedule();
}

std::function<void(std::function<void()>)> UiSession::Poster() const
{
    return [queue = std::weak_ptr<PostQueue>(mPosted)](std::function<void()> fn) {
        if (const auto q = queue.lock())
        {
            std::lock_guard<std::mutex> lock(q->mutex);
            q->pending.push_back(std::move(fn));
        }
    };
}

void UiSession::PostToUi(std::function<void()> fn)
{
    std::lock_guard<std::mutex> lock(mPosted->mutex);
    mPosted->pending.push_back(std::move(fn));
}

UiSession::~UiSession()
{
    *mAlive = false;
    mFolderLookup.reset();
    mTones.reset();
    mLink.SendRequest(R"({"type":"uiVisibility","visible":false})");
    mLink.SetViewAttached(false);
}

double UiSession::Now()
{
    using clock = std::chrono::steady_clock;
    return std::chrono::duration<double>(clock::now().time_since_epoch()).count();
}

void UiSession::Schedule()
{
    // Elements' timers are one-shot: each tick schedules the next.
    mView.post(kPumpInterval, [this, alive = mAlive] {
        if (!*alive)
        {
            return;
        }

        Pump();

        if (*alive)
        {
            Schedule();
        }
    });
}

void UiSession::Pump()
{
    // The host's own UI-thread work first (Nano Q's standalone devices), so what it answers is
    // collected just below.
    mLink.PumpOnUiThread();

    for (auto& message : mLink.TakeMessagesForView())
    {
        mClient.Enqueue(std::move(message));
    }

    mClient.Tick(Now());
    mClient.DrainPending();

    std::vector<std::function<void()>> posted;
    {
        std::lock_guard<std::mutex> lock(mPosted->mutex);
        posted.swap(mPosted->pending);
    }

    for (auto& fn : posted)
    {
        fn();
    }

    if (onTick)
    {
        onTick();
    }

    if (mDriver)
    {
        mDriver->Poll(mView);
    }
}

void UiSession::Repaint(cycfi::elements::element& element)
{
    // A widget that keeps its area is redrawn there, or not at all before its first draw: it is
    // new (and the rebuild that made it redraws its region) or not on screen. It is never
    // queued: Elements keeps a queued element as a pointer until the next poll, and a region
    // rebuilt before then (the looper strip, on its next state) would leave it dangling.
    if (const auto* drawn = dynamic_cast<const Drawn*>(&element))
    {
        if (drawn->DrawnArea())
        {
            mView.refresh(*drawn->DrawnArea());
        }

        return;
    }

    mView.refresh(element);
}
} // namespace nanoq::ui
