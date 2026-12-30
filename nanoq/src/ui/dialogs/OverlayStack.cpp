// What is open over the view, one on another. In the full layout it is one dialog or popover at a
// time, and a confirm over the dialog that asked it. In the small layouts some dialogs are pages
// (DialogParts::page): over the main view only, with the navigation and the bars free round them. A
// page stays while something from the bars, or another page, is open over it, and choosing where to
// go in the navigation closes them all, each as its own cross would.

#include "ui/shell/Shell.h"

#include "ui/effects/LayoutEditor.h"

#include <algorithm>
#include <utility>

namespace nanoq::ui
{
el::rect Shell::PageArea(bool full) const
{
    const auto view = ViewSize();

    if (mWide)
    {
        return {0.0f, 0.0f, view.x, view.y};
    }

    const float top = (mStack ? metrics::kStackTabBarHeight : 0.0f) + (full ? 0.0f : metrics::TopBarHeight());
    const float foot = full ? 0.0f : metrics::FooterHeight() + (mLooperOpen ? LooperStripHeight() : 0.0f);
    return {StageLeft(), top, view.x, std::max(top, view.y - foot)};
}

bool Shell::LowPage() const
{
    return !mWide && ViewSize().y < 440.0f && PageArea().width() >= 560.0f;
}

bool Shell::PageCovered() const
{
    return !mWide && (mLayoutEditor != nullptr || PageOnTop() ||
                      std::any_of(mUnderOverlays.begin(), mUnderOverlays.end(),
                                  [](const UnderOverlay& under) { return !under.kind.page.empty(); }));
}

// ── Opening ─────────────────────────────────────────────────────────────────────

void Shell::SuspendOverlay()
{
    // Kept as it is, live feeds and all.
    CloseDropdown();
    mUnderOverlays.push_back({std::exchange(mOverlay, nullptr), std::exchange(mOverlayCancel, nullptr),
                              std::exchange(mOnOverlayClosed, nullptr), std::exchange(mInstrumentSubs, {}),
                              std::exchange(mOverlayKind, {})});
}

void Shell::MakeRoom()
{
    CloseDropdown();
    CloseThemeFlyout();

    while (mOverlay && !PageOnTop())
    {
        CloseOverlay();
    }

    // A chooser a page was opened from is not to come back once another is open over the page.
    for (std::size_t i = mUnderOverlays.size(); i-- > 0;)
    {
        if (i < mUnderOverlays.size() && mUnderOverlays[i].kind.page.empty())
        {
            CloseOverlayLayer(mUnderOverlays[i].layer);
        }
    }
}

void Shell::AddOverlay(Ptr layer, OverlayKind kind)
{
    kind.asks = std::exchange(mNextOverlayInterrupts, false) && (mWide || kind.page.empty());

    if (!mWide && !kind.page.empty())
    {
        // Over whatever is open: its cross goes back to that.
        if (mOverlay)
        {
            SuspendOverlay();
        }
    }
    else if (kind.asks && mOverlay && !mOverlayKind.belongs && !mOptionsOpen)
    {
        // What the bars ask over a page is not the page's own question: it stays whatever is answered.
        kind.belongs = !(PageOnTop() && mFromFrame);
        SuspendOverlay();
    }
    else
    {
        MakeRoom();

        if (mOverlay)
        {
            SuspendOverlay();
        }
    }

    mOverlay = std::move(layer);
    mOverlayKind = std::move(kind);
    SettleOverlays();
    mSession.View().add(mOverlay);
}

void Shell::ShowPageOverlay(const std::string& page, std::function<Ptr()> dress)
{
    if (mWide && !mNextOverlayInterrupts)
    {
        MakeRoom(); // before `dress` makes what the closing one keeps too
    }

    // One of each: what it shows is kept once.
    if (mOverlay && mOverlayKind.page == page)
    {
        const bool interrupts = std::exchange(mNextOverlayInterrupts, false);
        PopOverlay();
        mNextOverlayInterrupts = interrupts;
    }

    for (const auto& under : mUnderOverlays)
    {
        if (under.kind.page == page)
        {
            CloseOverlayLayer(under.layer);
            break;
        }
    }

    OverlayKind kind;
    kind.page = page;
    kind.dress = std::move(dress);
    kind.slot = MakeSlot();
    auto layer = KeyLayer(kind.slot);
    auto& router = static_cast<KeyRouter&>(*layer);
    router.area = [this](const el::rect& bounds) { return mWide ? bounds : PageArea(); };
    router.onUse = [this] { mFromFrame = false; };
    router.onTabOut = [this](int direction) {
        if (mWide)
        {
            return false;
        }

        // On to the navigation and the bars, once this key is done with.
        mSession.View().post([this, direction, alive = mAlive] {
            if (*alive)
            {
                mKeys->TabInto(mSession.View(), direction);
            }
        });
        return true;
    };
    RedressOverlay(kind);
    AddOverlay(std::move(layer), std::move(kind));
}

void Shell::RedressOverlay(OverlayKind& kind)
{
    if (!kind.slot || !kind.dress)
    {
        return;
    }

    // What asked for it may be a button in the content that goes: kept until its click is done.
    if (auto old = std::exchange(kind.content, kind.dress()))
    {
        mSession.View().post([old = std::move(old)] {});
    }

    Fill(*kind.slot, kind.content);
}

void Shell::ShowPageDialog(const std::string& page, std::function<DialogParts()> make)
{
    ShowPageOverlay(page, [this, make = std::move(make), scroll = std::make_shared<std::weak_ptr<el::port_base>>()] {
        auto parts = make();
        return mWide ? BuildDialogCard(std::move(parts)) : BuildDialogPage(std::move(parts), *scroll);
    });
}

void Shell::RedressOverlay()
{
    RedressOverlay(mOverlayKind);
    mSession.View().layout();
    mSession.View().refresh();
}

void Shell::FitOverlaysToLayout()
{
    CloseDropdown();

    // A question over a page is answered as its Cancel would, so the page is not left waiting.
    while (mOverlay && mOverlayKind.page.empty())
    {
        const auto was = mOverlay;

        if (mOverlayKind.asks)
        {
            CancelOverlay();
        }

        if (mOverlay == was)
        {
            PopOverlay();
        }
    }

    for (std::size_t i = mUnderOverlays.size(); i-- > 0;)
    {
        if (i < mUnderOverlays.size() && mUnderOverlays[i].kind.page.empty())
        {
            CloseOverlayLayer(mUnderOverlays[i].layer);
        }
    }

    for (auto& under : mUnderOverlays)
    {
        RedressOverlay(under.kind);
    }

    if (mOverlay)
    {
        RedressOverlay();
    }

    SettleOverlays();
}

// ── Closing ─────────────────────────────────────────────────────────────────────

bool Shell::PopOverlay()
{
    CloseDropdown();
    mOverlayCancel = nullptr;

    // A dialog with live feeds (tuner, metronome) stops listening, and tells the engine it is
    // done, whether it was closed by its button or by a tap outside it.
    mInstrumentSubs.clear();
    const auto layer = mOverlay;

    if (auto closed = std::exchange(mOnOverlayClosed, nullptr))
    {
        closed();
    }

    if (mOverlay != layer)
    {
        return false; // closed already, by what it told
    }

    RemoveLayer(std::exchange(mOverlay, nullptr));
    mOverlayKind = {};

    if (!mUnderOverlays.empty())
    {
        auto under = std::move(mUnderOverlays.back());
        mUnderOverlays.pop_back();
        mOverlay = std::move(under.layer);
        mOverlayCancel = std::move(under.cancel);
        mOnOverlayClosed = std::move(under.onClosed);
        mInstrumentSubs = std::move(under.subs);
        mOverlayKind = std::move(under.kind);
    }

    SettleOverlays();
    return true;
}

void Shell::CloseOverlay()
{
    CloseThemeFlyout(); // opened from the Options sheet, it goes with it

    // A confirm opened over a dialog is done with: the dialog goes too (what it confirmed may
    // reopen it, up to date).
    while (std::exchange(mOverlayKind.belongs, false))
    {
        if (!PopOverlay())
        {
            return;
        }
    }

    PopOverlay();
}

void Shell::CancelOverlay()
{
    if (mOverlayCancel)
    {
        const auto cancel = mOverlayCancel; // it closes the overlay, which forgets it
        cancel();
        return;
    }

    DismissOverlay();
}

void Shell::DismissOverlay()
{
    if (!mOverlayKind.belongs)
    {
        CloseOverlay();
        return;
    }

    // Only the confirm goes; the dialog under it is the overlay again.
    mOnOverlayClosed = nullptr;
    PopOverlay();
}

void Shell::CloseOverlayLayer(const std::weak_ptr<el::element>& layer)
{
    const auto wanted = layer.lock();

    if (!wanted)
    {
        return;
    }

    if (wanted == mOverlay)
    {
        PopOverlay();
        return;
    }

    const auto found = std::find_if(mUnderOverlays.begin(), mUnderOverlays.end(),
                                    [&wanted](const UnderOverlay& under) { return under.layer == wanted; });

    if (found == mUnderOverlays.end())
    {
        return;
    }

    // Its own question goes with it.
    if (const auto above = std::next(found); above != mUnderOverlays.end() && above->kind.belongs)
    {
        CloseOverlayLayer(above->layer);
        CloseOverlayLayer(layer);
        return;
    }

    if (std::next(found) == mUnderOverlays.end() && mOverlayKind.belongs)
    {
        PopOverlay();
        CloseOverlayLayer(layer);
        return;
    }

    auto closing = std::move(*found);
    mUnderOverlays.erase(found);
    closing.subs.clear();

    if (closing.onClosed)
    {
        closing.onClosed();
    }

    RemoveLayer(std::move(closing.layer));
    SettleOverlays();
}

bool Shell::RaisePage(const std::string& page)
{
    if (mWide)
    {
        return false;
    }

    MakeRoom();

    if (mOverlay && mOverlayKind.page == page)
    {
        return true;
    }

    const auto found = std::find_if(mUnderOverlays.begin(), mUnderOverlays.end(),
                                    [&page](const UnderOverlay& under) { return under.kind.page == page; });

    if (found == mUnderOverlays.end())
    {
        return false;
    }

    // The layers in the stack's order, for a full layout where each shows.
    auto& view = mSession.View();
    view.post([&view, layer = found->layer] {
        auto& layers = view.content();
        const auto at = std::find(layers.begin(), layers.end(), layer);

        if (at != layers.end())
        {
            std::rotate(at, std::next(at), layers.end());
            layers.focus(layers.size() - 1);
        }
    });
    auto raised = std::move(*found);
    mUnderOverlays.erase(found);
    SuspendOverlay();
    mOverlay = std::move(raised.layer);
    mOverlayCancel = std::move(raised.cancel);
    mOnOverlayClosed = std::move(raised.onClosed);
    mInstrumentSubs = std::move(raised.subs);
    mOverlayKind = std::move(raised.kind);
    SettleOverlays();
    return true;
}

void Shell::SettleOverlays()
{
    // A page is the whole of what is open while it is on top; what it covers comes back with it gone.
    bool hidden = false;
    const auto show = [&hidden, this](const Ptr& layer, const OverlayKind& kind) {
        if (auto* router = dynamic_cast<KeyRouter*>(layer.get()))
        {
            router->Hide(hidden);
        }

        hidden = hidden || (!mWide && !kind.page.empty());
    };

    if (mOverlay)
    {
        show(mOverlay, mOverlayKind);
    }

    for (auto it = mUnderOverlays.rbegin(); it != mUnderOverlays.rend(); ++it)
    {
        show(it->layer, it->kind);
    }

    if (!mOverlay)
    {
        return;
    }

    // The one on top has the keys, where it had them.
    auto& view = mSession.View();
    view.post([this, &view, alive = mAlive, layer = mOverlay] {
        if (!*alive || layer != mOverlay)
        {
            return;
        }

        auto& layers = view.content();
        const auto found = std::find(layers.begin(), layers.end(), layer);

        if (found != layers.end() && layers.focus_index() != static_cast<int>(found - layers.begin()))
        {
            layers.focus(static_cast<std::size_t>(found - layers.begin()));
            layer->begin_focus(el::element::restore_previous);
            view.refresh();
        }
    });
}

// ── The navigation ──────────────────────────────────────────────────────────────

void Shell::LeavePagesThen(std::function<void()> go)
{
    if (!PageCovered())
    {
        mLeaving.reset();
        go();
        return;
    }

    mLeaving = Leaving{std::move(go), {}};
    ContinueLeaving();
}

void Shell::SettingsFromNav()
{
    if (mPage == Page::Settings && !PageCovered())
    {
        CloseSettings();
    }
    else
    {
        ShowPage(Page::Settings);
    }
}

void Shell::TunerFromNav()
{
    if (PageCovered())
    {
        LeavePagesThen([this] {
            if (!mTunerOpen)
            {
                OpenTuner();
            }
        });
        return;
    }

    ToggleTuner();
}

void Shell::ContinueLeaving()
{
    while (mLeaving)
    {
        const auto asked = mLeaving->asked.lock();

        if (mOverlay)
        {
            // A page's question waits for its answer (OnTick comes back here).
            if (mOverlayKind.asks && mOverlayKind.page.empty() && asked)
            {
                return;
            }

            // It stayed.
            if (mOverlay == asked)
            {
                mLeaving.reset();
                return;
            }

            mLeaving->asked = mOverlay;
            mFromFrame = false; // what it asks is its own
            CancelOverlay();
        }
        else if (mLayoutEditor)
        {
            if (mLayoutEditorLayer == asked)
            {
                // Saving, it closes once the engine has it, or stays with what went wrong.
                if (!mLayoutEditor->closeOnceSaved)
                {
                    mLeaving.reset();
                }

                return;
            }

            mLeaving->asked = mLayoutEditorLayer;
            mFromFrame = false;
            CloseLayoutEditor(true);
        }
        else
        {
            const auto go = std::move(mLeaving->go);
            mLeaving.reset();
            go();
        }
    }
}
} // namespace nanoq::ui
