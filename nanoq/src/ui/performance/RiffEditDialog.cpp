// Edit riff: the fields every riff dialog has (RiffForm.h), whether and where it was used, and its
// timing, with the metronome's own dialog for the beat. Under Advanced, the take's start and end on
// its waveform (the recording itself is kept whole), and export to a 16-bit WAV, DI or rendered.
// Saves in place (updateRiff).

#include "ui/dialogs/DialogChrome.h"
#include "ui/performance/RiffForm.h"
#include "ui/performance/Waveform.h"
#include "ui/shell/FrameParts.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/Looper.h"
#include "uiclient/Riffs.h"
#include "uiclient/UiShared.generated.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <functional>
#include <memory>
#include <string>
#include <vector>

namespace nanoq::ui
{
using guitarfx::uiclient::Topic;
using namespace riff_edit_detail;
namespace shared = guitarfx::uiclient::shared;

void Shell::OpenRiffEdit(const std::string& riffId, const std::string& takeId)
{
    const auto* riff = mState.riffs.Find(riffId);

    if (riff == nullptr)
    {
        return;
    }

    auto draft = MakeRiffEditDraft(*riff, takeId);

    if (draft->hasTake)
    {
        mSession.Commands().LoadRiffTakeForEdit(draft->takeId);
    }

    const auto original = std::make_shared<const RiffEditDraft>(*draft);
    const int updatedSerial = mState.riffs.updatedSerial;
    auto lastExportSerial = std::make_shared<int>(mState.riffs.exportSerial);
    auto lastAudioSerial =
        std::make_shared<int>(mState.riffs.editAudio.takeId == draft->takeId ? mState.riffs.editAudio.serial : -1);

    const auto label = [this](const char* text) {
        auto t = std::make_shared<Text>(mTheme, text, 11.0f, Weight::SemiBold);
        t->Colour(mTheme.TextMuted());
        return t;
    };
    const auto smallBtn = [this](const std::string& text, float minW = 30.0f) {
        auto b = std::make_shared<Button>(mTheme, text, std::function<void()>{}, Button::Style::Plain);
        b->MinWidth(minW).TextSize(11.0f);
        return b;
    };

    const auto form = BuildRiffForm(draft, true);

    // ── Timing controls ──
    auto tempoText = std::make_shared<Text>(mTheme, "", 12.0f, Weight::SemiBold);
    tempoText->Alignment(HAlign::Centre);
    auto tempoDown = smallBtn("-"), tempoUp = smallBtn("+");
    auto sigNumDown = smallBtn("-", 24.0f), sigNumUp = smallBtn("+", 24.0f);
    auto sigText = std::make_shared<Text>(mTheme, "", 11.5f, Weight::SemiBold);
    sigText->Alignment(HAlign::Centre);
    auto sigDenBtn = smallBtn("/4", 36.0f);
    auto clickCheck = std::make_shared<CheckBox>(mTheme, Tr("common.click"));
    auto metronomeBtn = smallBtn(Tr("riffs.fineTuneInTheMetronome"), 98.0f);

    // ── Optional Advanced toggle & controls ──
    auto advToggle = std::make_shared<IconButton>(mTheme, mIcons, "ui-caret", IconButton::Look::Ghost);
    advToggle->Label(Tr("common.advanced"), 12.0f).Size(110, 30).IconSize(12);

    auto wave = std::make_shared<Waveform>(mTheme, 92.0f);
    auto startText = std::make_shared<Text>(mTheme, "", 11.0f);
    auto summaryText = std::make_shared<Text>(mTheme, "", 11.0f, Weight::SemiBold);
    auto endText = std::make_shared<Text>(mTheme, "", 11.0f);
    startText->Colour(mTheme.TextSecondary());
    summaryText->Alignment(HAlign::Centre);
    summaryText->Colour(mTheme.Ink());
    endText->Alignment(HAlign::Right);
    endText->Colour(mTheme.TextSecondary());

    auto previewBtn = smallBtn(Tr("common.play"), 74.0f);
    auto repeatCheck = std::make_shared<CheckBox>(mTheme, Tr("common.repeat"));
    auto resetTrimBtn = smallBtn(Tr("riffs.resetBounds"), 104.0f);

    auto exportHint = std::make_shared<Text>(mTheme, "", 11.0f);
    exportHint->Colour(mTheme.TextMuted());
    auto exportDiBtn = smallBtn(Tr("riffs.exportDi"), 92.0f);
    auto exportRenderedBtn = smallBtn(Tr("riffs.exportRendered"), 122.0f);
    auto rateBtn = smallBtn(TrText(shared::kRenderSampleRates[draft->renderRateIndex].label), 96.0f);

    const auto saveRiff = std::make_shared<std::function<void()>>();
    const auto leave = [this, draft, original, collect = form->collect, saveRiff] {
        collect();

        if (SameRiffDraft(*draft, *original))
        {
            CloseOverlay();
            return;
        }

        const auto& name = original->title.empty() ? draft->title : original->title;
        AskToSave(
            Tr("presets.saveTheChangesTo", {{"name", name}}), [saveRiff] { (*saveRiff)(); },
            [this] { CloseOverlay(); });
    };
    form->cancel = leave;
    auto saveBtn = DialogButton(Tr("common.save"), [saveRiff] { (*saveRiff)(); }, true);
    auto cancelBtn = DialogButton(Tr("common.cancel"), leave, false);

    const auto previewing = [this, draft] {
        return mState.demo.playing && !draft->takeId.empty() && mState.demo.previewId == draft->takeId;
    };

    auto closePosted = std::make_shared<bool>(false);
    // The metronome's dialog is over this one, whose timing follows it.
    auto fineTuning = std::make_shared<bool>(false);
    auto sync = [this, draft, tempoText, sigText, sigDenBtn, clickCheck, wave, startText, summaryText, endText,
                 previewBtn, repeatCheck, resetTrimBtn, exportHint, exportDiBtn, exportRenderedBtn, rateBtn, saveBtn,
                 updatedSerial, closePosted, lastExportSerial, lastAudioSerial, previewing] {
        if (mState.riffs.updatedSerial != updatedSerial)
        {
            if (!*closePosted)
            {
                *closePosted = true;
                mSession.View().post([this, alive = mAlive] {
                    if (*alive)
                    {
                        CloseOverlay();
                    }
                });
            }

            return;
        }

        if (mState.riffs.exportSerial != *lastExportSerial)
        {
            *lastExportSerial = mState.riffs.exportSerial;
            draft->exportBusy = false;
        }

        const auto& editAudio = mState.riffs.editAudio;
        const bool haveAudio = draft->hasTake && editAudio.takeId == draft->takeId && !editAudio.peaks.empty();

        if (haveAudio && editAudio.serial != *lastAudioSerial)
        {
            *lastAudioSerial = editAudio.serial;

            if (editAudio.fullDurationSec > 0.0)
            {
                draft->fullDurationSec = editAudio.fullDurationSec;
            }

            if (!draft->trimDirty)
            {
                draft->trimStart = static_cast<float>(std::clamp(editAudio.trimStartRatio, 0.0, 1.0));
                draft->trimEnd = static_cast<float>(std::clamp(editAudio.trimEndRatio, 0.0, 1.0));
            }
        }

        char buf[64];
        std::snprintf(buf, sizeof(buf), "%.0f BPM", std::round(draft->tempoBpm));
        tempoText->Set(buf);
        std::snprintf(buf, sizeof(buf), "%d", draft->timeSigNum);
        sigText->Set(buf);
        sigDenBtn->Set("/" + std::to_string(draft->timeSigDen));
        clickCheck->Set(draft->click);

        saveBtn->Enabled(!TrimText(draft->title).empty());

        if (draft->advanced && draft->hasTake)
        {
            wave->Peaks(haveAudio ? editAudio.peaks : std::vector<float>{});
            wave->Empty(haveAudio ? std::string() : Tr("riffs.loadingWaveform"));
            wave->RangeEnabled(haveAudio);
            wave->Range(draft->trimStart, draft->trimEnd);

            const double startSec = draft->fullDurationSec * draft->trimStart;
            const double endSec = draft->fullDurationSec * draft->trimEnd;
            const double spanSec = std::max(0.0, endSec - startSec);
            const int bars = ComputeBars(spanSec, draft->tempoBpm, draft->timeSigNum, draft->timeSigDen);
            startText->Set(Tr("riffs.start", {{"marks", guitarfx::uiclient::FormatRiffSeconds(startSec)}}));
            endText->Set(Tr("riffs.end", {{"marks", guitarfx::uiclient::FormatRiffSeconds(endSec)}}));
            std::snprintf(buf, sizeof(buf), "%.2f s \xC2\xB7 ", spanSec);
            summaryText->Set(buf + Tr("looper.bars", {{"count", bars}}));

            previewBtn->Set(previewing() ? Tr("common.stop") : Tr("common.play")).Enabled(!draft->takeId.empty());
            repeatCheck->Set(draft->repeat);
            resetTrimBtn->Enabled(draft->trimStart > 0.0001f || draft->trimEnd < 0.9999f);

            const std::string presetName = mState.activePreset && !mState.activePreset->name.empty()
                                               ? mState.activePreset->name
                                               : std::string(Tr("riffs.currentSignalChain"));
            exportHint->Set(Tr("riffs.renderedUsesActivePreset", {{"presetName", presetName}}));
            exportDiBtn->Enabled(!draft->exportBusy && !draft->takeId.empty());
            exportRenderedBtn->Enabled(!draft->exportBusy && !draft->takeId.empty());
            rateBtn->Set(TrText(shared::kRenderSampleRates[draft->renderRateIndex].label));

            for (el::element* e : std::initializer_list<el::element*>{
                     wave.get(), startText.get(), summaryText.get(), endText.get(), previewBtn.get(), repeatCheck.get(),
                     resetTrimBtn.get(), exportHint.get(), exportDiBtn.get(), exportRenderedBtn.get(), rateBtn.get()})
            {
                mSession.Repaint(*e);
            }
        }

        for (el::element* e : std::initializer_list<el::element*>{tempoText.get(), sigText.get(), sigDenBtn.get(),
                                                                  clickCheck.get(), saveBtn.get()})
        {
            mSession.Repaint(*e);
        }
    };

    auto pushTimingToEngine = [this, draft, previewing](bool updateEnabled) {
        auto& cmd = mSession.Commands();
        cmd.SetMetronomeBpm(draft->tempoBpm);
        cmd.SetMetronomeTimeSignature(draft->timeSigNum, draft->timeSigDen);

        if (!draft->beatPattern.empty())
        {
            cmd.SetMetronomeBeatPattern(draft->beatPattern);
        }

        if (updateEnabled)
        {
            cmd.SetMetronomeEnabled(draft->click);
        }

        if (previewing())
        {
            cmd.SetRiffPreviewRegion(draft->trimStart, draft->trimEnd, draft->repeat, draft->click, draft->tempoBpm,
                                     draft->timeSigNum, draft->timeSigDen, draft->beatPattern);
        }
    };

    auto stepTempo = [draft, pushTimingToEngine, sync](double delta) {
        draft->tempoBpm = std::clamp(std::round(draft->tempoBpm) + delta, 30.0, 300.0);

        if (draft->click)
        {
            pushTimingToEngine(false);
        }

        sync();
    };
    auto stepSigNum = [draft, pushTimingToEngine, sync](int delta) {
        draft->timeSigNum = std::clamp(draft->timeSigNum + delta, 1, 16);
        draft->beatPattern.clear();

        if (draft->click)
        {
            pushTimingToEngine(false);
        }

        sync();
    };
    tempoDown->OnClick([stepTempo] { stepTempo(-1.0); });
    tempoUp->OnClick([stepTempo] { stepTempo(1.0); });
    sigNumDown->OnClick([stepSigNum] { stepSigNum(-1); });
    sigNumUp->OnClick([stepSigNum] { stepSigNum(1); });
    sigDenBtn->OnClick([draft, pushTimingToEngine, sync] {
        std::size_t idx = 1;

        for (std::size_t i = 0; i < kTimeSigDens.size(); ++i)
        {
            if (kTimeSigDens[i] == draft->timeSigDen)
            {
                idx = (i + 1) % kTimeSigDens.size();
                break;
            }
        }

        draft->timeSigDen = kTimeSigDens[idx];
        draft->beatPattern.clear();

        if (draft->click)
        {
            pushTimingToEngine(false);
        }

        sync();
    });
    clickCheck->onClick = [draft, pushTimingToEngine, sync] {
        draft->click = !draft->click;
        pushTimingToEngine(true);
        sync();
    };

    metronomeBtn->OnClick([this, pushTimingToEngine, fineTuning] {
        pushTimingToEngine(false);
        *fineTuning = true;
        mNextOverlayInterrupts = true;
        OpenMetronome();
    });
    auto followMetronome = [this, draft, fineTuning, sync] {
        if (!*fineTuning)
        {
            return;
        }

        if (!mOverlayKind.belongs)
        {
            *fineTuning = false;
            return;
        }

        const auto& m = mState.metronome;
        draft->tempoBpm = m.bpm > 0.0 ? m.bpm : draft->tempoBpm;
        draft->timeSigNum = m.timeSigNum > 0 ? m.timeSigNum : draft->timeSigNum;
        draft->timeSigDen = m.timeSigDen > 0 ? m.timeSigDen : draft->timeSigDen;
        draft->beatPattern = m.beatPattern.empty() ? draft->beatPattern : m.beatPattern;
        draft->click = m.enabled;
        sync();
    };

    wave->onRange = [this, draft, sync, previewing](float start, float end, bool done) {
        const bool startMoves = start != draft->trimStart;
        draft->trimStart = start;
        draft->trimEnd = end;
        draft->trimDirty = true;
        const double now = guitarfx::uiclient::LooperClockNow();

        // A moved start is played from at once, so that waits for the marker to be let go.
        if (previewing() && (done || (!startMoves && now - draft->lastRegionSend >= 0.08)))
        {
            draft->lastRegionSend = now;
            mSession.Commands().SetRiffPreviewRegion(start, end, draft->repeat);
        }

        sync();
    };

    previewBtn->OnClick([this, draft, previewing] {
        if (previewing())
        {
            mSession.Commands().StopDemo();
        }
        else if (!draft->takeId.empty())
        {
            const bool usePreset = frame::BoolSetting(mState.appSettings, frame::kRiffUsePresetSetting, false);
            mSession.Commands().PreviewRiffTakeRange(draft->takeId, draft->trimStart, draft->trimEnd, draft->repeat,
                                                     draft->click, draft->tempoBpm, draft->timeSigNum,
                                                     draft->timeSigDen, draft->beatPattern, usePreset, draft->presetId);
        }
    });

    repeatCheck->onClick = [this, draft, sync, previewing] {
        draft->repeat = !draft->repeat;

        if (previewing())
        {
            mSession.Commands().SetRiffPreviewRegion(draft->trimStart, draft->trimEnd, draft->repeat);
        }

        sync();
    };

    resetTrimBtn->OnClick([this, draft, sync, previewing] {
        draft->trimStart = 0.0f;
        draft->trimEnd = 1.0f;
        draft->trimDirty = true;

        if (previewing())
        {
            mSession.Commands().SetRiffPreviewRegion(0.0, 1.0, draft->repeat);
        }

        sync();
    });

    rateBtn->OnClick([draft, sync] {
        draft->renderRateIndex = (draft->renderRateIndex + 1) % shared::kRenderSampleRates.size();
        sync();
    });

    exportDiBtn->OnClick([this, draft, sync] {
        if (draft->exportBusy || draft->takeId.empty())
        {
            return;
        }

        draft->exportBusy = true;
        guitarfx::uiclient::UiCommands::RiffExport req;
        req.takeId = draft->takeId;
        req.mode = "di";
        req.hasTrim = true;
        req.startRatio = draft->trimStart;
        req.endRatio = draft->trimEnd;
        mSession.Commands().ExportRiffTake(req);
        sync();
    });

    exportRenderedBtn->OnClick([this, draft, sync] {
        if (draft->exportBusy || draft->takeId.empty())
        {
            return;
        }

        draft->exportBusy = true;
        guitarfx::uiclient::UiCommands::RiffExport req;
        req.takeId = draft->takeId;
        req.mode = "rendered";
        req.hasTrim = true;
        req.startRatio = draft->trimStart;
        req.endRatio = draft->trimEnd;
        req.renderSampleRate = shared::kRenderSampleRates[draft->renderRateIndex].value;
        mSession.Commands().ExportRiffTake(req);
        sync();
    });

    *saveRiff = [this, draft, collect = form->collect] {
        collect();
        const std::string cleanTitle = TrimText(draft->title);

        if (cleanTitle.empty())
        {
            return;
        }

        guitarfx::uiclient::UiCommands::RiffUpdate update;
        update.riffId = draft->riffId;
        update.takeId = draft->takeId;
        update.title = cleanTitle;
        update.categories = draft->categories;
        update.tags = draft->tags;
        update.notes = draft->notes;
        update.favorite = draft->favorite;
        update.used = draft->used;
        update.usedSongTitle = draft->used ? TrimText(draft->usedSongTitle) : std::string{};
        update.hasTiming = draft->hasTake;
        update.tempoBpm = draft->tempoBpm;
        update.timeSigNum = draft->timeSigNum;
        update.timeSigDen = draft->timeSigDen;
        update.metronomeClickEnabled = draft->click;
        update.beatPattern = draft->beatPattern;
        update.hasPreset = draft->hasTake;
        update.presetId = draft->presetId;
        update.presetName = draft->presetName;
        update.hasTrim = draft->hasTake && draft->trimDirty;
        update.trimStartRatio = draft->trimStart;
        update.trimEndRatio = draft->trimEnd;
        mSession.Commands().UpdateRiff(update);
    };

    form->changed = sync;

    std::vector<Ptr> body = std::move(form->rows);
    form->rows.clear();
    auto advancedSlot = MakeSlot();

    if (draft->hasTake)
    {
        const bool narrow = ViewSize().x < 560.0f;
        std::vector<Ptr> tempoRow{tempoDown,  HGap(4), FixedWidth(74, tempoText), HGap(4), tempoUp,  HGap(10),
                                  sigNumDown, HGap(2), FixedWidth(24, sigText),   HGap(2), sigNumUp, HGap(4),
                                  sigDenBtn,  HGap(10)};
        body.push_back(VGap(4));

        if (narrow)
        {
            tempoRow.push_back(Stretch());
            body.push_back(FixedHeight(34, Row(tempoRow)));
            body.push_back(FixedHeight(34, Row({Middle(clickCheck), HGap(10), metronomeBtn, Stretch()})));
        }
        else
        {
            tempoRow.insert(tempoRow.begin(), FixedWidth(84, label(TrUpper("riffs.timing"))));
            tempoRow.insert(tempoRow.end(), {Middle(clickCheck), Stretch(), metronomeBtn});
            body.push_back(FixedHeight(34, Row(tempoRow)));
        }

        body.push_back(VGap(8));
        body.push_back(FixedHeight(32, Row({advToggle, Stretch()})));

        auto trimHint = std::make_shared<Text>(mTheme, Tr("riffs.nonDestructiveFullRecordingStays"), 11.0f);
        trimHint->Colour(mTheme.TextMuted());
        // On its own line where the window is narrow.
        std::vector<Ptr> play{previewBtn, HGap(6), Middle(repeatCheck), HGap(8), resetTrimBtn, HGap(8)};
        play.push_back(narrow ? Stretch() : Middle(trimHint));
        std::vector<Ptr> advanced{
            VGap(8), wave,
            VGap(4), FixedHeight(18, Row({startText, Stretch(), summaryText, Stretch(), endText})),
            VGap(6), FixedHeight(32, Row(play))};

        if (narrow)
        {
            advanced.push_back(FixedHeight(18, trimHint));
        }

        advanced.insert(advanced.end(),
                        {VGap(10), FixedHeight(16, Row({label(TrUpper("riffs.exportWav16Bit")), Stretch()})),
                         FixedHeight(18, exportHint), VGap(4),
                         FixedHeight(34, Row({exportDiBtn, HGap(8), exportRenderedBtn, Stretch(), rateBtn}))});
        auto advancedRows = Col(std::move(advanced));
        auto showAdvanced = [draft, advancedSlot, advancedRows, toggle = std::weak_ptr<IconButton>(advToggle)] {
            Fill(*advancedSlot, draft->advanced ? advancedRows : VGap(0));

            if (const auto b = toggle.lock())
            {
                b->Lit(draft->advanced);
            }
        };
        showAdvanced();
        advToggle->onClick = [this, draft, showAdvanced, sync] {
            draft->advanced = !draft->advanced;
            showAdvanced();
            sync();
            mSession.View().layout();
            mSession.View().refresh();
        };
        body.push_back(advancedSlot);
    }

    ShowDialog({.title = Tr("common.editRiff"),
                .body = Col(std::move(body)),
                .actions = {cancelBtn, saveBtn},
                .width = 680.0f,
                .height = 820.0f,
                .fitsBody = true,
                .padY = 14.0f,
                .onClose = leave});

    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Riffs, sync));
    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Demo, sync));

    mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Metronome, followMetronome));

    mOnOverlayClosed = [this, form, previewing, saveRiff] {
        form->changed = nullptr;

        if (previewing())
        {
            mSession.Commands().StopDemo();
        }
    };

    sync();
}
} // namespace nanoq::ui
