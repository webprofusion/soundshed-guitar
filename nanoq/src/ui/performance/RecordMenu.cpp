// RecordMenu.cpp - Auto Record's flyout on the footer's Rec button, as the web UI's autoRecord.ts:
// record a riff, keep what was just played, and how much of it the engine holds.

#include "i18n/Strings.h"
#include "ui/shell/Shell.h"
#include "uiclient/Riffs.h"
#include "uiclient/UiCommands.h"
#include "uiclient/UiShared.generated.h"

#include <algorithm>

namespace nanoq::ui
{
using guitarfx::Tr;
using guitarfx::uiclient::FormatClock;

void Shell::PressFooterRecord(el::rect anchor)
{
    if (mState.autoRecord.available)
    {
        OpenRecordMenu(anchor);
    }
    else
    {
        OpenRiffCapture(true);
    }
}

std::string Shell::FooterRecordTooltip() const
{
    const auto& a = mState.autoRecord;
    return a.On() ? Tr("autoRecord.recIsOn", {{"time", FormatClock(a.filledSeconds)}}) : Tr("app.recordRiff");
}

void Shell::OpenRecordMenu(el::rect anchor)
{
    const auto& a = mState.autoRecord;
    const bool canKeep = a.CanKeep();
    std::vector<MenuItem> items{{Tr("app.recordRiff"), false, false, [this] { OpenRiffCapture(true); }}};

    MenuItem toggle{Tr("autoRecord.title"), a.enabled, false, [this, anchor, on = a.enabled] {
                        mSession.Commands().SetAutoRecordEnabled(!on);
                        OpenRecordMenu(anchor); // a choice of settings leaves the flyout open
                    }};
    toggle.subtitle = canKeep     ? Tr("autoRecord.holding", {{"time", FormatClock(a.filledSeconds)}})
                      : a.enabled ? std::string(Tr("autoRecord.nothingYet"))
                                  : std::string(Tr("autoRecord.off"));
    toggle.tooltip = Tr("autoRecord.description");
    items.push_back(std::move(toggle));

    MenuItem keep{Tr("autoRecord.keepLast"), false, false, [this] { mSession.Commands().KeepAutoRecord(); }};
    keep.disabled = !canKeep;

    if (canKeep)
    {
        keep.subtitle = FormatClock(std::max(1, a.performanceSeconds));
    }

    items.push_back(std::move(keep));

    MenuItem save{Tr("autoRecord.keepAndContinue"), false, false, [this] { mSession.Commands().SaveAutoRecord(); }};
    save.tooltip = Tr("autoRecord.keepAndContinueTip");
    save.disabled = !a.CanSaveBars();

    if (a.CanSaveBars())
    {
        save.subtitle = Tr("autoRecord.bars", {{"count", a.performanceBars}});
    }

    items.push_back(std::move(save));
    items.push_back({Tr("autoRecord.keepUpTo"), false, true, {}});

    for (const int seconds : guitarfx::uiclient::shared::kAutoRecordSecondsOptions)
    {
        const std::string label = seconds < 60 ? Tr("autoRecord.seconds", {{"count", seconds}})
                                               : Tr("autoRecord.minutes", {{"count", seconds / 60}});
        MenuItem length{label, seconds == a.seconds, false, [this, anchor, seconds] {
                            mSession.Commands().SetAutoRecordSeconds(seconds);
                            OpenRecordMenu(anchor);
                        }};
        length.disabled = !a.enabled;
        items.push_back(std::move(length));
    }

    OpenDropdown(anchor, std::move(items), 240.0f, true);
}

void Shell::SyncAutoRecord()
{
    if (mState.autoRecord.On() != mAutoRecordOn)
    {
        mAutoRecordOn = mState.autoRecord.On();
        Mark(kTransport);
    }
    else if (const auto button = mRecordButton.lock())
    {
        button->Tooltip(FooterRecordTooltip());
    }
}

void Shell::OpenKeptAutoRecord()
{
    const auto& capture = mState.riffs.capture;

    if (capture.source != "autoRecord" || capture.serial == mAutoRecordSerial ||
        capture.phase != guitarfx::uiclient::RiffCapture::Phase::Complete)
    {
        return;
    }

    mAutoRecordSerial = capture.serial;
    mAutoRecordTakeId = capture.takeId;
    mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive)] {
        if (alive.lock())
        {
            OpenRiffCapture(false);
        }
    });
}
} // namespace nanoq::ui
