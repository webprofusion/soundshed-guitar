// The EQ dialog the web UI uses for the Global EQ and the Practice Tool's backing-track EQ
// (eq-modal.html, practice-tool-eq-modal.html, css/modals/eq.css): the shared dialog frame
// with an Enabled switch in its header, the EQ Curve card with the handles over the spectrum,
// and the Parametric EQ card with each band's Gain, Freq and Q (and its type, where it has a
// choice of them) in a card of its own. With more than four bands, one band's card shows at a
// time, under the buttons that pick it. One dialog, two sources of parameters.

#include "ui/dialogs/DialogChrome.h"
#include "ui/effects/EnumPicker.h"
#include "ui/effects/EqBandStrip.h"
#include "ui/shell/Shell.h"

#include "dsp/EffectGuids.h"
#include "ui/UiText.h"
#include "uiclient/EqBands.h"
#include "uiclient/ParamFormat.h"
#include "uiclient/PracticeTool.h"

#include <algorithm>
#include <cmath>

namespace nanoq::ui
{
using guitarfx::uiclient::Topic;

namespace
{
constexpr float kBandKnob = 60.0f;    // a knob's cell in a band card, where the dialog has the room
constexpr float kMinBandKnob = 50.0f; // and the least it can be before the bands go two to a row
constexpr float kBandCardSlack = 2.0f;
constexpr float kBandGap = 18.0f;
constexpr float kBandRowGap = 12.0f;
constexpr float kSectionPad = 16.0f;
constexpr float kCurveHeight = 160.0f;                       // the plot, where the window is tall enough
constexpr float kMinCurveHeight = 96.0f;                     // and the least it gives up to before the dialog scrolls
constexpr float kCurveChrome = 10.0f + 16.0f + 8.0f + 12.0f; // the curve card round its plot
constexpr float kBandHeight = 10.0f + 24.0f + 8.0f + 63.0f + 8.0f; // a band card: padding, title, knobs
constexpr float kDialogMaxWidth = 900.0f;
constexpr float kDialogPadX = 20.0f;
constexpr float kLowGap = 8.0f;  // a phone on its side: between its bands,
constexpr float kLowPadY = 6.0f; // and round the page and under the curve
constexpr float kMinLowCurve = 70.0f;
constexpr float kMinLowKnob = 40.0f; // under this the four bands scroll sideways as more do
constexpr float kLowBandHeight = 4.0f + 24.0f + 2.0f + 63.0f + 3.0f;
constexpr float kLowBandBar = 8.0f; // the scroll bar's, under more bands than fit across

/// A band's card in a row that a finger scrolls: a drag may start on it, as between two of them.
class BandFace final : public Surface
{
  public:
    using Surface::Surface;

    bool wants_control() const override
    {
        return false;
    }
};

constexpr float kTitleRow = 28.0f; // the section's title, or the band buttons, with the Bands choice
constexpr float kTitleGap = 12.0f;
constexpr float kBandsChoice = 116.0f; // "Bands" and its picker, at the title row's right

/// A picker chip's width for its longest choice, so it does not move as the choice changes.
float ChipWidth(const std::vector<std::string>& labels)
{
    float width = 0.0f;

    for (const auto& label : labels)
    {
        width = std::max(width, MeasureTextWidth(label, Font(Weight::SemiBold).size(11.0f)));
    }

    return std::ceil(width) + 34.0f;
}
} // namespace

void Shell::OpenEqDialog(EqDialogSpec spec)
{
    // Whatever overlay is up goes first, so its close cannot take this dialog's plot with it.
    MakeRoom();
    const auto kept = std::make_shared<const EqDialogSpec>(std::move(spec));
    const auto sync = std::make_shared<std::function<void()>>();

    if (kept->page.empty())
    {
        ShowDialog(BuildEqDialog(*kept, *sync));
    }
    else
    {
        // Built again for another size of window.
        ShowPageDialog(kept->page, [this, kept, sync] {
            auto parts = BuildEqDialog(*kept, *sync);
            (*sync)();
            return parts;
        });
        NameOverlay(kept->title, {});
    }

    // The dialog's plot goes with it, and the spectrum watch back to the effect editor's.
    mOnOverlayClosed = [this, kept] {
        mOverlayPlot.reset();

        if (kept->onClosed)
        {
            kept->onClosed();
        }
    };

    if (kept->topic)
    {
        mInstrumentSubs.push_back(mSession.Client().Subscribe(*kept->topic, [sync] { (*sync)(); }));
    }

    (*sync)();
}

DialogParts Shell::BuildEqDialog(const EqDialogSpec& spec, std::function<void()>& sync)
{
    const std::string effectType = spec.source.effectType;
    auto syncs = std::make_shared<std::vector<std::function<void()>>>();
    auto read = spec.source.read;
    auto write = spec.source.write;
    auto plot = MakeEqPlot(spec.source, true);

    const auto resync = [this] {
        if (mOverlayPlot)
        {
            SyncEqPlot(*mOverlayPlot);
        }
    };

    // ── The bands, each in its card (.eq-band) ──
    // Four across where the dialog is wide enough, their knobs drawn in a little where it nearly
    // is (an 800 px window), and two rows of two below that. At their full width the four cards
    // were wider than a small window's dialog, and nothing fixes a dialog's width below what it
    // holds: the dialog took the whole window, and the window grew to hold it (800 x 480 went to
    // 854 and stayed there).
    const bool page = !mWide && !spec.page.empty();
    const auto area = PageArea();
    // A page too low for the whole of it: the Bands choice in its title line, and under the curve
    // one row of all the bands, with less round them.
    const bool low = page && LowPage();
    const float dialogWidth = std::min(kDialogMaxWidth, std::max(280.0f, ViewSize().x - 32.0f));
    const float sectionWidth = page && !low ? std::min(kDialogMaxWidth, area.width() - 2.0f * kDialogPagePadX)
                               : low        ? area.width() - 2.0f * kDialogPagePadX
                                            : dialogWidth - 2.0f * kDialogPadX;
    const float bandRoom = low ? sectionWidth : sectionWidth - 2.0f * kSectionPad;
    const float bandGap = low ? kLowGap : kBandGap;
    const auto knobFor = [bandRoom, bandGap](int columns) {
        const float card = (bandRoom - static_cast<float>(columns - 1) * bandGap) / static_cast<float>(columns);
        return std::min(kBandKnob, std::floor((card - kBandCardSlack) / 3.0f));
    };
    const int columns = low || knobFor(4) >= kMinBandKnob ? 4 : 2;
    const float bandKnob = low ? std::max(kMinLowKnob, knobFor(columns)) : knobFor(columns);
    const float bandCard = std::max(
        3.0f * bandKnob + kBandCardSlack,
        low ? std::min(3.0f * kBandKnob + kBandCardSlack, std::floor((bandRoom - 3.0f * kLowGap) / 4.0f)) : 0.0f);

    // Which of a parameter's `count` choices is chosen.
    const auto choiceOf = [read](const std::string& key, std::size_t count) {
        return [read, key, last = static_cast<int>(count) - 1] {
            const auto params = read();
            const auto found = params.find(key);
            return found != params.end() ? std::clamp(static_cast<int>(std::lround(found->second)), 0, last) : 0;
        };
    };

    // How many bands: a drop-down list of `labels`, in value order. `kept` is what sets it later.
    const auto bandsPicker = [this, choiceOf, write, resync](const std::string& key, std::vector<std::string> labels,
                                                             std::vector<std::function<void()>>& kept) {
        const float width = ChipWidth(labels);
        auto chip = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Chip);
        chip->Size(width, 24).Caret(true);
        chip->AccessName(Tr("effects.bands"));
        const auto chosen = choiceOf(key, labels.size());
        chip->onClick = [this, key, labels, width, chosen, write, resync, c = chip.get()] {
            std::vector<MenuItem> items;

            for (int i = 0; i < static_cast<int>(labels.size()); ++i)
            {
                items.push_back({labels[static_cast<std::size_t>(i)], i == chosen(), false, [key, i, write, resync] {
                                     write(key, i, true);
                                     resync();
                                 }});
            }

            OpenDropdown(c->Bounds(), std::move(items), std::max(120.0f, width));
        };
        kept.push_back([this, chip, labels, chosen] {
            chip->Label(labels[static_cast<std::size_t>(chosen())], 11.0f);
            mSession.Repaint(*chip);
        });
        return chip;
    };

    // A band's shape: its curve and name, opening the flyout of shapes over the dialog.
    const auto shapePicker = [this, choiceOf, write, resync, syncs](const std::string& key, int band, float room) {
        guitarfx::uiclient::EffectParamInfo info;
        info.key = key;
        info.name = Tr("common.shape");
        info.unit = "enum";
        info.labels = guitarfx::uiclient::EqBandTypeLabels(band);
        info.labelIcons = guitarfx::uiclient::EqBandTypeIcons(band);
        info.maxValue = static_cast<double>(info.labels.size() - 1);
        info.step = 1.0;
        info.control = "picker";
        auto trigger = std::make_shared<EnumPickerTrigger>(mTheme, mIcons, info);
        trigger->Compact(std::min(room, EnumPickerTrigger::CompactWidthFor(info.labels)));
        trigger->AccessName(info.name);
        const auto chosen = choiceOf(key, info.labels.size());
        trigger->onClick = [this, info, chosen, write, resync, t = trigger.get()] {
            OpenEnumChooser(
                info, t->Bounds(), chosen(),
                [key = info.key, write, resync](std::size_t choice) {
                    write(key, static_cast<double>(choice), true);
                    resync();
                },
                true);
        };
        syncs->push_back([this, trigger, chosen] {
            trigger->Set(chosen());
            mSession.Repaint(*trigger);
        });
        return trigger;
    };

    const auto makeCard = [this, effectType, read, write, resync, syncs, shapePicker, bandKnob, bandCard,
                           low](int index) -> Ptr {
        const auto* type = mState.FindEffectType(effectType);
        const auto band = guitarfx::uiclient::DescribeEqBand(read(), index);
        std::vector<Ptr> knobs{Stretch()};

        const std::pair<std::string, const char*> settings[] = {
            {band.gainKey, Tr("common.gain")}, {band.freqKey, Tr("common.freq")}, {band.qKey, "Q"}};

        for (const auto& setting : settings)
        {
            const std::string key = setting.first;
            const auto* found = type != nullptr ? type->FindParam(key) : nullptr;

            if (found == nullptr || (key == band.gainKey && !band.hasGain))
            {
                continue;
            }

            const auto info = *found;
            auto knob = std::make_shared<ParamKnob>(mTheme, setting.second);
            knob->Units(guitarfx::uiclient::ParamUnitsOf(info));
            knob->onChange = [info, key, write, resync, k = knob.get()](double position) {
                const double v =
                    guitarfx::uiclient::SnapParamValue(info, guitarfx::uiclient::ParamPositionToValue(info, position));
                k->SetValueText(guitarfx::uiclient::FormatParamValue(info, v));
                write(key, v, true);
                resync();
            };
            knob->onReset = [info, key, write, resync] {
                write(key, info.defaultValue, true);
                resync();
            };
            syncs->push_back([this, knob, info, key, read] {
                const auto params = read();
                const auto value = params.find(key);
                const double v = value != params.end() ? value->second : info.defaultValue;
                knob->Update(guitarfx::uiclient::ParamValueToPosition(info, v),
                             guitarfx::uiclient::FormatParamValue(info, v));
                mSession.Repaint(*knob);
            });
            knob->CellWidth(bandKnob);
            knobs.push_back(FixedWidth(bandKnob, Centred(knob)));
        }

        knobs.push_back(Stretch());

        auto name = std::make_shared<Text>(mTheme, Upper(band.label), 11.0f, Weight::SemiBold);
        name->Colour(mTheme.ModalText()).Fixed(true);
        std::vector<Ptr> heading{Stretch(), Middle(name)};

        if (!band.typeKey.empty())
        {
            const float named = MeasureTextWidth(Upper(band.label), Font(Weight::SemiBold).size(11.0f));
            heading.push_back(HGap(8));
            heading.push_back(Middle(shapePicker(band.typeKey, index, bandCard - named - 14.0f)));
        }

        heading.push_back(Stretch());
        Ptr inside = Col({FixedHeight(24, Row(heading)), VGap(low ? 2.0f : 8.0f), FixedHeight(63, Row(knobs))});

        if (low)
        {
            return FixedWidth(bandCard, Over(Pad(0, 4, 0, 3, inside),
                                             el::share(BandFace(mTheme.ModalBg(), mTheme.ModalRule(), 8.0f))));
        }

        return FixedWidth(
            bandCard, Over(Pad(0, 10, 0, 8, inside), el::share(Surface(mTheme.ModalBg(), mTheme.ModalRule(), 8.0f))));
    };

    // The card keeps the four bands' height whatever the number of bands, so the dialog stays put.
    const float rowCount = columns == 4 ? 1.0f : 2.0f;
    const float bandsHeight = rowCount * kBandHeight + (rowCount - 1.0f) * kBandRowGap;
    const float sectionCard = kSectionPad + kTitleRow + kTitleGap + bandsHeight + 18.0f;

    // The plot gives up height to a short window before the dialog has to scroll: at 800 x 480
    // the bands were cut 50 px short of their card's foot.
    const float aroundPlot = kDialogHeaderHeight + 2.0f * 18.0f + kCurveChrome + 16.0f + sectionCard;
    const float pageRoom = area.height() - PageBarHeight(false);
    const float curveHeight =
        low    ? std::max(kMinLowCurve, std::floor(pageRoom - 2.0f * kLowPadY - kLowBandHeight - 2.0f * kLowBandBar))
        : page ? std::clamp(pageRoom - 20.0f - kCurveChrome - 12.0f - sectionCard, kMinCurveHeight, kCurveHeight)
               : std::clamp(std::max(200.0f, ViewSize().y - 40.0f) - aroundPlot, kMinCurveHeight, kCurveHeight);
    const float curveCard = kCurveChrome + curveHeight;

    // ── The EQ Curve card (.eq-visualizer) ──
    const auto small = [this](const std::string& text, HAlign align) {
        auto t = std::make_shared<Text>(mTheme, text, 11.0f, Weight::SemiBold);
        t->AccessHeading(3); // a section title, to a screen reader
        t->Colour(mTheme.ModalTextSecondary()).Alignment(align);
        return t;
    };
    auto curve =
        Over(Pad(12, 10, 12, 12,
                 Col({FixedHeight(16, Row({small(Upper(Tr("common.eqCurve")), HAlign::Left), small("\xC2\xB1"
                                                                                                   "18 dB",
                                                                                                   HAlign::Right)})),
                      VGap(8), FixedHeight(curveHeight, plot)})),
             el::share(Surface(mTheme.ModalBg(), mTheme.ModalRule(), 8.0f)));

    if (low)
    {
        // The plot alone, in the frame it draws itself.
        curve = FixedHeight(curveHeight, plot);
        mOverlayPlot->plot->MinHeight(curveHeight);
    }

    // ── The Parametric EQ card (.eq-section) ──
    auto controls = MakeSlot();
    auto picked = std::make_shared<int>(0);       // the band whose controls show, with more than four
    auto tapped = std::make_shared<bool>(false);  // whether it was tapped, and so shows its Q handles
    auto shape = std::make_shared<std::string>(); // what `controls` was built for
    auto refill = std::make_shared<std::function<void()>>();
    auto bandScroll = std::make_shared<std::weak_ptr<el::port_base>>(); // a low page's row of bands
    const auto fill = [this, read, syncs, bandsPicker, makeCard, controls, picked, tapped, shape, columns, bandRoom,
                       bandsHeight, page, low, bandCard, bandScroll, bandChoice = spec.bandChoice,
                       weakRefill = std::weak_ptr(refill)] {
        const auto params = read();
        const int count = bandChoice ? guitarfx::uiclient::EqBandCount(params) : guitarfx::uiclient::kEqStandardBands;
        const bool oneBand = !low && count > guitarfx::uiclient::kEqStandardBands;

        if (*picked >= count)
        {
            *picked = count - 1;
            *tapped = false;
        }

        std::vector<std::string> labels;
        std::string wanted = std::to_string(count) + (oneBand ? ":" + std::to_string(*picked) : "") + ":";

        for (int i = 0; i < count; ++i)
        {
            const auto band = guitarfx::uiclient::DescribeEqBand(params, i);
            labels.push_back(band.label);
            wanted += oneBand && i != *picked ? "" : band.hasGain ? "g" : "-";
        }

        if (mOverlayPlot)
        {
            mOverlayPlot->plot->SetSelected(oneBand || *tapped ? *picked : -1, *tapped);
            mSession.Repaint(*mOverlayPlot->plot);
        }

        if (wanted == *shape)
        {
            return;
        }

        *shape = wanted;
        syncs->clear();

        if (low)
        {
            std::vector<Ptr> row;

            for (int i = 0; i < count; ++i)
            {
                if (i > 0)
                {
                    row.push_back(HGap(kLowGap));
                }

                row.push_back(makeCard(i));
            }

            const float across = static_cast<float>(count) * (bandCard + kLowGap) - kLowGap;

            if (across > bandRoom)
            {
                Fill(*controls,
                     KeptHScroll(Col({FixedHeight(kLowBandHeight, FixedWidth(across, Tight(row))), VGap(kLowBandBar)}),
                                 *bandScroll));
            }
            else
            {
                row.insert(row.begin(), Stretch());
                row.push_back(Stretch());
                Fill(*controls, Col({FixedHeight(kLowBandHeight, Row(row)), Stretch()}));
            }

            for (auto& fn : *syncs)
            {
                fn();
            }

            mSession.View().layout();
            mSession.View().refresh();
            return;
        }

        // ── The title row: the title, or the band buttons where they fit beside the Bands choice ──
        const float choice = bandChoice ? kBandsChoice : 0.0f;
        Ptr title;
        std::vector<Ptr> rows;

        if (oneBand)
        {
            // Posted: the button that was pressed is in what this fills again.
            const auto pick = [this, picked, tapped, weakRefill](int band) {
                *picked = band;
                *tapped = true;
                mSession.View().post([weakRefill] {
                    if (const auto run = weakRefill.lock())
                    {
                        (*run)();
                    }
                });
            };
            auto strip = BuildEqBandStrip(mTheme, labels, *picked, bandRoom - choice - 12.0f, pick);

            // Wrapped, they go over the card, which has two rows' height there.
            if (strip.height > kTitleRow)
            {
                strip = BuildEqBandStrip(mTheme, labels, *picked, bandRoom, pick);
                rows.push_back(FixedHeight(strip.height, strip.element));
                rows.push_back(VGap(kBandRowGap));
            }
            else
            {
                title = Middle(FixedHeight(strip.height, strip.element));
            }

            rows.push_back(FixedHeight(kBandHeight, Row({Stretch(), makeCard(*picked), Stretch()})));
            rows.push_back(Stretch());
        }
        else
        {
            for (int first = 0; first < count; first += columns)
            {
                std::vector<Ptr> row{Stretch()};

                for (int i = first; i < std::min(count, first + columns); ++i)
                {
                    if (i > first)
                    {
                        row.push_back(HGap(kBandGap));
                    }

                    row.push_back(makeCard(i));
                }

                row.push_back(Stretch());

                if (!rows.empty())
                {
                    rows.push_back(VGap(kBandRowGap));
                }

                rows.push_back(FixedHeight(kBandHeight, Row(row)));
            }
        }

        if (!title)
        {
            // A page's narrower card has no room for it beside the choice, under the page's own title.
            auto text = std::make_shared<Text>(
                mTheme, page && bandRoom < 2.0f * choice + 160.0f ? "" : Tr("common.parametricEq"), 14.0f,
                Weight::SemiBold);
            text->Colour(mTheme.ModalText()).Alignment(HAlign::Centre);
            title = Pad(oneBand ? 0.0f : choice, 0, 0, 0, text);
        }

        Ptr titleRow = title;

        if (bandChoice)
        {
            auto label = std::make_shared<Text>(mTheme, Tr("effects.bands"), 11.0f, Weight::SemiBold);
            label->Colour(mTheme.ModalTextSecondary()).Fixed(true);
            const auto counts = guitarfx::uiclient::EqBandChoices();
            titleRow =
                Row({title,
                     FixedWidth(choice, Row({Stretch(), Middle(label), HGap(8),
                                             Middle(bandsPicker(guitarfx::uiclient::kEqBandsKey, counts, *syncs))}))});
        }

        Fill(*controls, Col({FixedHeight(kTitleRow, titleRow), VGap(kTitleGap), FixedHeight(bandsHeight, Col(rows))}));

        for (auto& fn : *syncs)
        {
            fn();
        }

        mSession.View().layout();
        mSession.View().refresh();
    };
    *refill = fill;

    if (mOverlayPlot)
    {
        mOverlayPlot->plot->onBandSelect = [this, picked, tapped, refill, bandScroll, read, bandCard,
                                            bandRoom](int band) {
            *picked = band;
            *tapped = true;
            (*refill)();

            // Its card, where the row of them is wider than the page.
            if (const auto scroller = bandScroll->lock())
            {
                const float across =
                    static_cast<float>(guitarfx::uiclient::EqBandCount(read())) * (bandCard + kLowGap) - kLowGap;
                const float at = static_cast<float>(band) * (bandCard + kLowGap) + 0.5f * (bandCard - bandRoom);
                scroller->halign(std::clamp(at / std::max(1.0f, across - bandRoom), 0.0f, 1.0f));
                mSession.View().refresh();
            }
        };
    }

    auto section = Over(Pad(kSectionPad, kSectionPad, kSectionPad, 18, controls),
                        el::share(Surface(mTheme.ModalRaised(), mTheme.ModalRule(), 10.0f)));

    // ── The header: the switch, with its state in words, and Reset ──
    auto enabled = std::make_shared<ToggleSwitch>(mTheme, spec.enabled());
    enabled->AccessName(spec.title);
    auto enabledLabel = std::make_shared<Text>(mTheme, Tr("common.off"), 11.0f, Weight::SemiBold);
    enabledLabel->Colour(mTheme.ModalTextSecondary());
    const auto showEnabled = [this, weakSwitch = std::weak_ptr<ToggleSwitch>(enabled),
                              weakLabel = std::weak_ptr<Text>(enabledLabel), getter = spec.enabled] {
        const auto toggle = weakSwitch.lock();
        const auto label = weakLabel.lock();

        if (toggle && label)
        {
            toggle->Set(getter());
            label->Set(getter() ? Tr("common.on2") : Tr("common.off"));
            mSession.Repaint(*toggle);
            mSession.Repaint(*label);
        }
    };
    enabled->onClick = [showEnabled, getter = spec.enabled, setter = spec.setEnabled] {
        setter(!getter());
        showEnabled();
    };
    std::vector<Ptr> header;
    auto headSyncs = std::make_shared<std::vector<std::function<void()>>>();

    if (low && spec.bandChoice)
    {
        auto label = std::make_shared<Text>(mTheme, Tr("effects.bands"), 11.0f, Weight::SemiBold);
        label->Colour(mTheme.ModalTextSecondary()).Fixed(true);
        header.push_back(Tight(
            {Middle(label), HGap(8),
             Middle(bandsPicker(guitarfx::uiclient::kEqBandsKey, guitarfx::uiclient::EqBandChoices(), *headSyncs)),
             HGap(8)}));
    }

    header.push_back(Tight({Middle(enabled), HGap(8), FixedWidth(24, Middle(enabledLabel))}));

    if (spec.reset)
    {
        auto reset = std::make_shared<Button>(
            mTheme, Tr("common.reset"),
            [reset = spec.reset, syncs, resync, refill] {
                reset();
                (*refill)();

                for (auto& fn : *syncs)
                {
                    fn();
                }

                resync();
            },
            Button::Style::Plain);
        reset->TextSize(11.0f).MinWidth(64);

        if (page)
        {
            reset->Height(kDialogPageBarButton);
        }

        header.push_back(reset);
    }

    sync = [this, syncs, headSyncs, showEnabled, refill] {
        (*refill)(); // a cut has no Gain, and the number of bands may have changed

        for (auto& fn : *headSyncs)
        {
            fn();
        }

        for (auto& fn : *syncs)
        {
            fn();
        }

        showEnabled();

        if (mOverlayPlot)
        {
            SyncEqPlot(*mOverlayPlot);
        }
    };

    Ptr body =
        low ? Col({curve, VGap(kLowBandBar), FixedHeight(kLowBandHeight + kLowBandBar, controls)})
            : Col({FixedHeight(curveCard, curve), VGap(page ? 12.0f : 16.0f), FixedHeight(sectionCard, section)});

    return {.title = spec.title,
            .body = body,
            .headerExtras = header,
            .width = dialogWidth,
            .height = kDialogHeaderHeight + 2.0f * 18.0f + curveCard + 16.0f + sectionCard,
            .padX = kDialogPadX,
            .padY = low ? kLowPadY : 18.0f};
}

void Shell::OpenGlobalEq()
{
    // The Global EQ: the global chain's post EQ, over the output's spectrum. The engine does not
    // echo a global chain edit, so the knobs follow the mirrored state.
    auto& commands = mSession.Commands();
    const auto params = [this]() -> std::map<std::string, double> {
        if (const auto* node = mState.globalChain.postChainGraph.FindNode("global_eq"))
        {
            return node->params;
        }

        return {};
    };
    const auto enabled = [this] {
        const auto* node = mState.globalChain.postChainGraph.FindNode("global_eq");
        return node != nullptr && node->enabled;
    };

    EqDialogSpec spec;
    spec.title = Tr("common.globalEq");
    spec.source.effectType = guitarfx::EffectGuids::kEqParametric;
    spec.source.address = {"post", "global_eq", {}};
    spec.source.feedKeys = {"post::global_eq"};
    spec.source.read = params;
    spec.source.write = [&commands](const std::string& key, double value, bool) {
        commands.SetGlobalChainParam("eq." + key, value);
    };
    spec.enabled = enabled;
    spec.setEnabled = [&commands](bool on) { commands.SetGlobalChainToggle("eq.enabled", on); };
    spec.reset = [this, &commands] {
        if (const auto* type = mState.FindEffectType(guitarfx::EffectGuids::kEqParametric))
        {
            for (const auto& info : type->parameters)
            {
                // Flat again, with as many bands as were chosen.
                if (info.key == guitarfx::uiclient::kEqBandsKey)
                {
                    continue;
                }

                commands.SetGlobalChainParam("eq." + info.key, info.defaultValue);
            }
        }
    };
    spec.topic = Topic::GlobalChain;
    spec.bandChoice = true;
    spec.page = "globalEq";
    OpenEqDialog(std::move(spec));
}

void Shell::OpenPracticeEq()
{
    // The backing-track EQ: the same ParametricEQEffect as the signal path's, on the track only.
    EqDialogSpec spec;
    spec.title = Tr("common.backingTrackEq");
    spec.source.effectType = guitarfx::EffectGuids::kEqParametric;
    spec.source.read = [this]() { return mPractice->GetEq().params; };
    spec.source.write = [this](const std::string& key, double value, bool) { mPractice->SetEqParam(key, value); };
    spec.enabled = [this] { return mPractice->GetEq().enabled; };
    spec.setEnabled = [this](bool on) { mPractice->SetEqEnabled(on); };
    spec.reset = [this] { mPractice->ResetEq(); };
    spec.onClosed = [this] { Mark(kPage); }; // the EQ button's light
    spec.topic = Topic::PracticeTool;
    OpenEqDialog(std::move(spec));
}
} // namespace nanoq::ui
