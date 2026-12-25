// Edit Riff dialog for Nano Q, matching the web UI's riffEditorModal.ts:
//  - Default view: metadata (Title, Favourite, pill-based Categories & Tags with one-click
//    suggestions, Notes, Used + Song Title) and timing (Tempo, Time Signature, live Click
//    toggle, and Metronome... button that opens the Metronome modal and syncs changes back).
//    Saves in place via updateRiff without rewriting WAVs or appending duplicate takes.
//  - Collapsible Advanced section (expanded by default): non-destructive Start/End waveform
//    editing, trimmed preview/repeat, Reset Bounds, and 16-bit WAV export (DI or Rendered
//    through the active preset, with optional render sample rate).

#include "ui/dialogs/DialogChrome.h"
#include "ui/performance/RiffEditHelpers.h"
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
        draft->audioRequested = true;
        mSession.Commands().LoadRiffTakeForEdit(draft->takeId);
    }

    auto present = std::make_shared<std::function<void()>>();
    auto presetScroll = std::make_shared<std::weak_ptr<el::port_base>>();
    auto rebuilding = std::make_shared<bool>(false);
    std::weak_ptr<std::function<void()>> weakPresent = present;
    *present = [this, draft, presetScroll, rebuilding, weakPresent] {
        *rebuilding = true;
        CloseOverlay();
        *rebuilding = false;

        const int updatedSerial = mState.riffs.updatedSerial;
        auto lastExportSerial = std::make_shared<int>(mState.riffs.exportSerial);
        auto lastAudioSerial =
            std::make_shared<int>(mState.riffs.editAudio.takeId == draft->takeId ? mState.riffs.editAudio.serial : -1);

        const auto label = [this](const char* text) {
            auto t = std::make_shared<Text>(mTheme, text, 10.0f, Weight::SemiBold);
            t->Colour(mTheme.TextMuted());
            return t;
        };
        const auto smallBtn = [this](const std::string& text, float minW = 30.0f) {
            auto b = std::make_shared<Button>(mTheme, text, std::function<void()>{}, Button::Style::Plain);
            b->MinWidth(minW).TextSize(11.0f);
            return b;
        };

        auto holdPresent = weakPresent.lock();
        auto scheduleRebuild = [this, holdPresent] {
            if (!holdPresent)
            {
                return;
            }

            mSession.View().post([alive = mAlive, holdPresent] {
                if (*alive)
                {
                    (*holdPresent)();
                }
            });
        };

        if (draft->pickingPreset)
        {
            auto listSlot = MakeSlot();
            auto refillList = [this, draft, listSlot, scheduleRebuild] {
                std::vector<Ptr> rows;
                auto addChoice = [&](const std::string& id, const std::string& rawName, const std::string& display) {
                    auto btn = std::make_shared<Button>(
                        mTheme, display,
                        [draft, id, rawName, scheduleRebuild] {
                            draft->presetId = id;
                            draft->presetName = id.empty() ? std::string{} : rawName;
                            draft->pickingPreset = false;
                            scheduleRebuild();
                        },
                        Button::Style::Flat);
                    btn->Selected(draft->presetId == id).TextSize(11.5f);
                    rows.push_back(FixedHeight(30, btn));
                    rows.push_back(VGap(2));
                };

                addChoice("", "", Tr("riffs.noneUseActivePreset"));

                for (const auto* p : FilterPresetsForRiff(mState.presetList, draft->presetSearch))
                {
                    const std::string rawName = p->name.empty() ? p->id : p->name;
                    addChoice(p->id, rawName,
                              p->id == mState.activePresetId ? Tr("riffs.active", {{"label", rawName}}) : rawName);
                }

                Fill(*listSlot, Col(std::move(rows)));
            };
            refillList();

            auto [searchEl, searchBox] = el::input_box(Tr("common.searchPresets"), Font(Weight::Regular), 1.0f);
            std::shared_ptr<el::basic_input_box> search = searchBox;
            search->set_text(draft->presetSearch);
            search->on_text = [this, draft, refillList](std::string_view text) {
                draft->presetSearch = std::string(text);
                refillList();
                mSession.View().layout();
                mSession.View().refresh();
            };
            search->on_escape = [draft, scheduleRebuild] {
                draft->pickingPreset = false;
                scheduleRebuild();
            };

            auto backBtn = std::make_shared<Button>(
                mTheme, Tr("common.back"),
                [draft, scheduleRebuild] {
                    draft->pickingPreset = false;
                    scheduleRebuild();
                },
                Button::Style::Plain);
            backBtn->MinWidth(84);

            ShowDialog({.title = Tr("riffs.chooseRiffPreset"),
                        .body = Col({FixedHeight(34, PadXY(0, 1, el::share(std::move(searchEl)))), VGap(8),
                                     KeptVScroll(Pad(0, 0, 12, 0, listSlot), *presetScroll)}),
                        .actions = {backBtn},
                        .width = 500.0f,
                        .height = 480.0f,
                        .padY = 14.0f});
            return;
        }

        // ── Metadata fields ──
        auto [titleEl, titleBox] = el::input_box(Tr("common.title"), Font(Weight::Regular), 1.0f);
        auto [catAddEl, catAddBox] = el::input_box(Tr("riffs.addCategory"), Font(Weight::Regular), 1.0f);
        auto [tagAddEl, tagAddBox] = el::input_box(Tr("common.addTag"), Font(Weight::Regular), 1.0f);
        auto [notesEl, notesBox] = el::input_box(Tr("common.notes"), Font(Weight::Regular), 1.0f);
        auto [songEl, songBox] = el::input_box(Tr("riffs.songOrProjectTitleOptional"), Font(Weight::Regular), 1.0f);
        std::shared_ptr<el::basic_input_box> title = titleBox, catAdd = catAddBox, tagAdd = tagAddBox, notes = notesBox,
                                             song = songBox;
        title->set_text(draft->title);
        notes->set_text(draft->notes);
        song->set_text(draft->usedSongTitle);

        auto favourite = std::make_shared<CheckBox>(mTheme, Tr("common.favourite"));
        auto usedCheck = std::make_shared<CheckBox>(mTheme, Tr("common.used"));

        const auto captureInputsIntoDraft = [draft, title, catAdd, tagAdd, notes, song] {
            draft->title = title->get_utf8();
            AddItemsFromInput(draft->categories, catAdd->get_utf8());
            AddItemsFromInput(draft->tags, tagAdd->get_utf8());
            draft->notes = notes->get_utf8();
            draft->usedSongTitle = song->get_utf8();
        };

        auto buildPillStrip = [this, draft, captureInputsIntoDraft, scheduleRebuild](
                                  bool forCategories, std::shared_ptr<el::basic_input_box> box, Ptr boxPtr) {
            auto& items = forCategories ? draft->categories : draft->tags;
            auto addBtn = std::make_shared<Button>(
                mTheme, "+",
                [draft, forCategories, box, captureInputsIntoDraft, scheduleRebuild] {
                    captureInputsIntoDraft();
                    box->set_text("");
                    scheduleRebuild();
                },
                Button::Style::Plain);
            addBtn->MinWidth(30).TextSize(12.0f);
            box->on_enter = [captureInputsIntoDraft, box, scheduleRebuild](std::string_view) {
                captureInputsIntoDraft();
                box->set_text("");
                scheduleRebuild();
                return true;
            };

            std::vector<Ptr> chipRow;

            for (const auto& item : items)
            {
                auto pill = std::make_shared<Button>(
                    mTheme, item + " \xC3\x97",
                    [draft, forCategories, item, captureInputsIntoDraft, scheduleRebuild] {
                        captureInputsIntoDraft();
                        auto& vec = forCategories ? draft->categories : draft->tags;
                        vec.erase(std::remove(vec.begin(), vec.end(), item), vec.end());
                        scheduleRebuild();
                    },
                    Button::Style::Flat);
                pill->Selected(true).TextSize(10.5f);
                chipRow.push_back(pill);
                chipRow.push_back(HGap(4));
            }

            const auto suggestions = CollectSuggestions(mState.riffs, forCategories, items);
            const std::size_t maxChips = items.size() < 4 ? 4 - items.size() : 1;

            for (std::size_t i = 0; i < suggestions.size() && i < maxChips; ++i)
            {
                const std::string sug = suggestions[i];
                auto chip = std::make_shared<Button>(
                    mTheme, "+ " + sug,
                    [draft, forCategories, sug, captureInputsIntoDraft, scheduleRebuild] {
                        captureInputsIntoDraft();
                        auto& vec = forCategories ? draft->categories : draft->tags;

                        if (!HasItemCaseInsensitive(vec, sug))
                        {
                            vec.push_back(sug);
                        }

                        scheduleRebuild();
                    },
                    Button::Style::Flat);
                chip->TextSize(10.5f);
                chipRow.push_back(chip);
                chipRow.push_back(HGap(4));
            }

            chipRow.push_back(Stretch());
            return Col({FixedHeight(32, Row({PadXY(0, 1, std::move(boxPtr)), HGap(6), addBtn})), VGap(4),
                        FixedHeight(32, HScroll(Row(std::move(chipRow))))});
        };

        // ── Preset controls ──
        auto presetValueText = std::make_shared<Text>(mTheme, "", 11.5f);
        presetValueText->Colour(mTheme.Ink());
        auto presetChooseBtn = smallBtn(Tr("common.choose2"), 82.0f);
        auto presetActiveBtn = smallBtn(Tr("common.useActive"), 86.0f);
        auto presetClearBtn = smallBtn(Tr("common.clear"), 54.0f);

        // ── Timing controls ──
        auto tempoText = std::make_shared<Text>(mTheme, "", 12.0f, Weight::SemiBold);
        tempoText->Alignment(HAlign::Centre);
        auto tempoDown = smallBtn("-"), tempoUp = smallBtn("+");
        auto sigNumDown = smallBtn("-", 24.0f), sigNumUp = smallBtn("+", 24.0f);
        auto sigText = std::make_shared<Text>(mTheme, "", 11.5f, Weight::SemiBold);
        sigText->Alignment(HAlign::Centre);
        auto sigDenBtn = smallBtn("/4", 36.0f);
        auto clickCheck = std::make_shared<CheckBox>(mTheme, Tr("common.click"));
        auto metronomeBtn = smallBtn(Tr("riffs.metronome"), 98.0f);

        // ── Optional Advanced toggle & controls ──
        auto advToggle = std::make_shared<Button>(
            mTheme, draft->advanced ? "v  Advanced - Start/End Trim & Export" : ">  Advanced - Start/End Trim & Export",
            std::function<void()>{}, Button::Style::Plain);
        advToggle->TextSize(11.0f);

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

        auto saveBtn =
            std::make_shared<Button>(mTheme, Tr("riffs.saveChanges"), std::function<void()>{}, Button::Style::Primary);
        saveBtn->MinWidth(120);
        auto cancelBtn =
            std::make_shared<Button>(mTheme, Tr("common.cancel"), [this] { CloseOverlay(); }, Button::Style::Plain);
        cancelBtn->MinWidth(84);

        const auto previewing = [this, draft] {
            return mState.demo.playing && !draft->takeId.empty() && mState.demo.previewId == draft->takeId;
        };

        auto closePosted = std::make_shared<bool>(false);
        auto sync = [this, draft, favourite, usedCheck, presetValueText, presetActiveBtn, presetClearBtn, tempoText,
                     sigText, sigDenBtn, clickCheck, wave, startText, summaryText, endText, previewBtn, repeatCheck,
                     resetTrimBtn, exportHint, exportDiBtn, exportRenderedBtn, rateBtn, saveBtn, title, updatedSerial,
                     closePosted, lastExportSerial, lastAudioSerial, previewing] {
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

            favourite->Set(draft->favorite);
            usedCheck->Set(draft->used);
            presetValueText->Set(ResolvePresetDisplayName(mState, draft->presetId, draft->presetName));
            presetValueText->Colour(draft->presetId.empty() ? mTheme.TextMuted() : mTheme.Ink());
            presetActiveBtn->Enabled(!mState.activePresetId.empty() && draft->presetId != mState.activePresetId);
            presetClearBtn->Enabled(!draft->presetId.empty());

            char buf[64];
            std::snprintf(buf, sizeof(buf), "%.0f BPM", std::round(draft->tempoBpm));
            tempoText->Set(buf);
            std::snprintf(buf, sizeof(buf), "%d", draft->timeSigNum);
            sigText->Set(buf);
            sigDenBtn->Set("/" + std::to_string(draft->timeSigDen));
            clickCheck->Set(draft->click);

            saveBtn->Enabled(!TrimText(title->get_utf8()).empty());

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
                         wave.get(), startText.get(), summaryText.get(), endText.get(), previewBtn.get(),
                         repeatCheck.get(), resetTrimBtn.get(), exportHint.get(), exportDiBtn.get(),
                         exportRenderedBtn.get(), rateBtn.get()})
                {
                    mSession.Repaint(*e);
                }
            }

            for (el::element* e :
                 std::initializer_list<el::element*>{favourite.get(), usedCheck.get(), presetValueText.get(),
                                                     presetActiveBtn.get(), presetClearBtn.get(), tempoText.get(),
                                                     sigText.get(), sigDenBtn.get(), clickCheck.get(), saveBtn.get()})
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

        favourite->onClick = [draft, sync] {
            draft->favorite = !draft->favorite;
            sync();
        };
        usedCheck->onClick = [draft, sync] {
            draft->used = !draft->used;
            sync();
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

        metronomeBtn->OnClick([this, draft, holdPresent, captureInputsIntoDraft, pushTimingToEngine] {
            captureInputsIntoDraft();
            pushTimingToEngine(false);
            OpenMetronome();
            mOnOverlayClosed = [this, draft, holdPresent] {
                if (mState.metronome.bpm > 0.0)
                {
                    draft->tempoBpm = mState.metronome.bpm;
                }

                if (mState.metronome.timeSigNum > 0)
                {
                    draft->timeSigNum = mState.metronome.timeSigNum;
                }

                if (mState.metronome.timeSigDen > 0)
                {
                    draft->timeSigDen = mState.metronome.timeSigDen;
                }

                if (!mState.metronome.beatPattern.empty())
                {
                    draft->beatPattern = mState.metronome.beatPattern;
                }

                draft->click = mState.metronome.enabled;

                if (holdPresent)
                {
                    mSession.View().post([alive = mAlive, holdPresent] {
                        if (*alive)
                        {
                            (*holdPresent)();
                        }
                    });
                }
            };
        });

        advToggle->OnClick([this, draft, captureInputsIntoDraft, scheduleRebuild] {
            captureInputsIntoDraft();
            draft->advanced = !draft->advanced;

            if (draft->advanced && draft->hasTake && !draft->audioRequested)
            {
                draft->audioRequested = true;
                mSession.Commands().LoadRiffTakeForEdit(draft->takeId);
            }

            scheduleRebuild();
        });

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

        presetChooseBtn->OnClick([draft, captureInputsIntoDraft, scheduleRebuild] {
            captureInputsIntoDraft();
            draft->presetSearch.clear();
            draft->pickingPreset = true;
            scheduleRebuild();
        });
        presetActiveBtn->OnClick([this, draft, sync] {
            if (!mState.activePresetId.empty())
            {
                draft->presetId = mState.activePresetId;
                draft->presetName = mState.activePreset ? mState.activePreset->name : std::string{};
                sync();
            }
        });
        presetClearBtn->OnClick([draft, sync] {
            draft->presetId.clear();
            draft->presetName.clear();
            sync();
        });

        previewBtn->OnClick([this, draft, previewing] {
            if (previewing())
            {
                mSession.Commands().StopDemo();
            }
            else if (!draft->takeId.empty())
            {
                const bool usePreset = frame::BoolSetting(mState.appSettings, frame::kRiffUsePresetSetting, false);
                mSession.Commands().PreviewRiffTakeRange(
                    draft->takeId, draft->trimStart, draft->trimEnd, draft->repeat, draft->click, draft->tempoBpm,
                    draft->timeSigNum, draft->timeSigDen, draft->beatPattern, usePreset, draft->presetId);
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

        saveBtn->OnClick([this, draft, captureInputsIntoDraft] {
            captureInputsIntoDraft();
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
        });

        title->on_text = [sync](std::string_view) { sync(); };
        title->on_escape = [this] { CloseOverlay(); };
        catAdd->on_escape = [this] { CloseOverlay(); };
        tagAdd->on_escape = [this] { CloseOverlay(); };
        notes->on_escape = [this] { CloseOverlay(); };
        song->on_escape = [this] { CloseOverlay(); };

        std::vector<Ptr> body;
        body.push_back(FixedHeight(38, Row({FixedWidth(84, label(TrUpper("common.title"))),
                                            PadXY(0, 2, el::share(std::move(titleEl))), HGap(8), Middle(favourite)})));
        body.push_back(VGap(2));
        body.push_back(FixedHeight(62, Row({FixedWidth(84, label(TrUpper("common.categories"))),
                                            buildPillStrip(true, catAdd, el::share(std::move(catAddEl)))})));
        body.push_back(VGap(2));
        body.push_back(FixedHeight(62, Row({FixedWidth(84, label(TrUpper("common.tags"))),
                                            buildPillStrip(false, tagAdd, el::share(std::move(tagAddEl)))})));
        body.push_back(VGap(2));
        body.push_back(FixedHeight(
            38, Row({FixedWidth(84, label(TrUpper("common.notes"))), PadXY(0, 2, el::share(std::move(notesEl)))})));
        body.push_back(FixedHeight(38, Row({FixedWidth(84, label(TrUpper("common.used"))), Middle(usedCheck), HGap(8),
                                            PadXY(0, 2, el::share(std::move(songEl)))})));

        if (draft->hasTake)
        {
            body.push_back(VGap(4));
            body.push_back(
                FixedHeight(32, Row({FixedWidth(84, label(TrUpper("common.preset"))), Middle(presetValueText),
                                     Stretch(), presetChooseBtn, HGap(4), presetActiveBtn, HGap(4), presetClearBtn})));
            body.push_back(VGap(4));
            body.push_back(FixedHeight(
                34, Row({FixedWidth(84, label(TrUpper("riffs.timing"))), tempoDown, HGap(4), FixedWidth(74, tempoText),
                         HGap(4), tempoUp, HGap(10), sigNumDown, HGap(2), FixedWidth(24, sigText), HGap(2), sigNumUp,
                         HGap(4), sigDenBtn, HGap(10), Middle(clickCheck), Stretch(), metronomeBtn})));
            body.push_back(VGap(8));
            body.push_back(FixedHeight(32, advToggle));

            if (draft->advanced)
            {
                auto trimHint = std::make_shared<Text>(mTheme, Tr("riffs.nonDestructiveFullRecordingStays"), 11.0f);
                trimHint->Colour(mTheme.TextMuted());

                body.push_back(VGap(8));
                body.push_back(wave);
                body.push_back(VGap(4));
                body.push_back(FixedHeight(18, Row({startText, Stretch(), summaryText, Stretch(), endText})));
                body.push_back(VGap(6));
                body.push_back(FixedHeight(32, Row({previewBtn, HGap(6), Middle(repeatCheck), HGap(8), resetTrimBtn,
                                                    HGap(8), Middle(trimHint), Stretch()})));
                body.push_back(VGap(10));
                body.push_back(FixedHeight(16, Row({label(TrUpper("riffs.exportWav16Bit")), Stretch(), exportHint})));
                body.push_back(VGap(4));
                body.push_back(FixedHeight(34, Row({exportDiBtn, HGap(8), exportRenderedBtn, Stretch(),
                                                    Middle(label(TrUpper("common.rate"))), HGap(6), rateBtn})));
            }
        }

        const float dialogHeight = !draft->hasTake ? 410.0f : (draft->advanced ? 744.0f : 516.0f);

        ShowDialog({.title = Tr("common.editRiff"),
                    .body = Col(std::move(body)),
                    .actions = {cancelBtn, saveBtn},
                    .width = 680.0f,
                    .height = dialogHeight,
                    .padY = 14.0f});

        mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Riffs, sync));
        mInstrumentSubs.push_back(mSession.Client().Subscribe(Topic::Demo, sync));

        mOnOverlayClosed = [this, rebuilding, previewing] {
            if (!*rebuilding && previewing())
            {
                mSession.Commands().StopDemo();
            }
        };

        sync();
    };

    (*present)();
}
} // namespace nanoq::ui
