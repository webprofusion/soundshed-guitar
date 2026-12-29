// Tones > Your Presets: the setlist builder down the right of the cards, as the web UI's
// (tonesPanel/setlistBuilder.ts, css/tones.css). It is the Performance tab's banks and pads
// (PadsView.cpp, PadWidgets.h), compact, with what building needs added:
//
// - a card dragged onto a pad goes on that pad (asking first when it replaces another), and one
//   dropped elsewhere on the column goes on the first empty pad;
// - a pad dragged onto a pad with a preset moves it there in the setlist's order, and onto an
//   empty pad puts it there (MoveSetlistPad);
// - the bank shows its configured pad count (4, 6 or 8); a pad's × empties it; a tap plays it,
//   as on the Performance tab;
// - the banks: step, jump to any, add, rename and delete, and the pad count (shared with the
//   Performance tab and the web UI).
//
// The toolbar's Setlist button shows and hides it (tones.local.setlistPanel, shared with the web).

#include "config/AppConfig.generated.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/PresetBrowse.h"

#include <algorithm>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
constexpr const char* kSetlistPanelSetting = guitarfx::settings::kTonesLocalSetlistPanel;
} // namespace

bool Shell::TonesSetlistShown() const
{
    // Kept from the setting: a phone's list has no room to give it by default.
    if (Phone())
    {
        return mPhoneSetlistOpen;
    }

    const auto it = mState.appSettings.find(kSetlistPanelSetting);
    return it == mState.appSettings.end() || !it->is_boolean() || it->get<bool>();
}

std::string Shell::TonesSetlistSignature() const
{
    if (!TonesSetlistShown())
    {
        return "-";
    }

    std::string s = mState.activeSetlistId + "|" + std::to_string(mState.setlistCursor) + "|" +
                    std::to_string(PerformancePadCount(mState)) + "|" + mPadsEditingId + "|" +
                    (mPadsEditAfterCreate ? "+" + *mPadsEditAfterCreate : std::string());

    for (const auto& setlist : mState.setlists)
    {
        s += "|s" + setlist.id + ":" + setlist.name + ":" + (setlist.bank ? std::to_string(*setlist.bank) : "-");

        for (const auto& id : setlist.presetIds)
        {
            s += "," + id;
        }
    }

    return s;
}

void Shell::AddPresetToSetlistBank(const std::string& presetId)
{
    const Setlist* setlist = ActiveSetlist(mState);

    if (setlist == nullptr || presetId.empty())
    {
        return;
    }

    const int padCount = PerformancePadCount(mState);
    const int limit = std::min(padCount, static_cast<int>(setlist->presetIds.size()));
    int emptySlot = -1;

    for (int i = 0; i < limit; ++i)
    {
        if (setlist->presetIds[static_cast<std::size_t>(i)].empty())
        {
            emptySlot = i;
            break;
        }
    }

    if (emptySlot < 0 && limit < padCount)
    {
        emptySlot = limit;
    }

    if (emptySlot < 0 || emptySlot >= padCount)
    {
        return;
    }

    AssignSetlistPad(emptySlot, presetId);
}

Ptr Shell::BuildTonesSetlist(float width)
{
    const Setlist* setlist = ActiveSetlist(mState);
    const int padCount = PerformancePadCount(mState);

    // ── The heading: SETLIST and Add bank; under it the bank to jump to and the pad count ──
    auto title = std::make_shared<Text>(mTheme, Tr("common.setlist"), 13.0f, Weight::SemiBold);
    title->AccessHeading(2);
    auto add =
        std::make_shared<Button>(mTheme, Tr("setlist.addBank"), [this] { AddSetlistBank(); }, Button::Style::Plain);
    add->TextSize(11.0f).MinWidth(88);

    // On a phone all of it is one line, and the page's bar says what it is.
    const bool phone = Phone();
    std::vector<Ptr> controls;

    if (phone)
    {
        controls.push_back(FixedWidth(88, Middle(FixedHeight(28, add))));
        controls.push_back(HGap(6));
    }

    if (mState.setlists.size() > 1 && setlist != nullptr)
    {
        auto bank = std::make_shared<PickerField>(mTheme, mIcons);
        bank->AccessName(Tr("common.bank2"));
        bank->Set(SetlistBankLabel(setlist) + " \xC2\xB7 " + setlist->name);
        bank->onClick = [this, weak = std::weak_ptr<PickerField>(bank)] {
            const auto field = weak.lock();
            const auto* active = ActiveSetlist(mState);

            if (!field)
            {
                return;
            }

            std::vector<MenuItem> items;

            for (const auto& s : mState.setlists)
            {
                items.push_back({SetlistBankLabel(&s) + " \xC2\xB7 " + s.name, active != nullptr && s.id == active->id,
                                 false, [this, id = s.id] {
                                     mPadsEditingId.clear();
                                     mPadsNameBox.reset();
                                     mSession.Commands().SelectSetlist(id);
                                 }});
            }

            OpenDropdown(field->Bounds(), std::move(items), std::max(200.0f, field->Bounds().width()));
        };
        controls.push_back(Stretch(bank));
        controls.push_back(HGap(8));
    }
    else
    {
        controls.push_back(Stretch());
    }

    auto padsLabel = std::make_shared<Text>(mTheme, TrUpper("setlist.pads"), 10.0f, Weight::SemiBold);
    padsLabel->Colour(mTheme.TextSecondary());

    if (!phone)
    {
        controls.push_back(FixedWidth(30, Middle(padsLabel)));
        controls.push_back(HGap(6));
    }

    auto count = std::make_shared<PickerField>(mTheme, mIcons);
    count->AccessName(Tr("setlist.padsPerBank"));
    count->Set(std::to_string(padCount));
    count->onClick = [this, padCount, weak = std::weak_ptr<PickerField>(count)] {
        const auto field = weak.lock();

        if (!field)
        {
            return;
        }

        std::vector<MenuItem> items;

        for (const int n : {4, 6, 8})
        {
            items.push_back({std::to_string(n), n == padCount, false, [this, n] {
                                 mSession.Commands().SetSetting(kPerformancePadCountSetting, n);
                                 Mark(kPage);
                             }});
        }

        OpenDropdown(field->Bounds(), std::move(items), std::max(80.0f, field->Bounds().width()));
    };
    controls.push_back(FixedWidth(56, count));

    // ── The bank strip and the pads, two across ──
    auto strip = BuildSetlistBankStrip();
    const bool editing = setlist != nullptr && mPadsEditingId == setlist->id;
    Ptr pads;

    if (setlist != nullptr)
    {
        const auto cells = BuildSetlistPads(true);
        std::vector<Ptr> rows;

        for (std::size_t i = 0; i + 1 < cells.size(); i += 2)
        {
            if (i > 0)
            {
                rows.push_back(VGap(8));
            }

            rows.push_back(FixedHeight(88, Row({cells[i], HGap(8), cells[i + 1]})));
        }

        pads = Col(rows);
    }
    else
    {
        pads = EmptyState(Tr("setlist.noSetlistSelected"), Tr("setlist.addABankThenDrag"));
    }

    // The help line (.tones-setlist-hint, the web's SETLIST_BUILDER_HINT).
    auto hint = std::make_shared<Paragraph>(mTheme, Tr("setlist.dragPresetsFromTheList"),
                                            std::max(120.0f, width - 6.0f), 11.0f);
    hint->Colour(mTheme.TextSecondary());

    std::vector<Ptr> column;

    if (phone)
    {
        column = {FixedHeight(32, Row(controls)), VGap(8), FixedHeight(editing ? 136.0f : 50.0f, strip), VGap(8), pads};
    }
    else
    {
        column = {FixedHeight(30, Row({Middle(title), Stretch(), Middle(FixedHeight(28, add))})),
                  VGap(8),
                  FixedHeight(30, Row(controls)),
                  VGap(8),
                  hint,
                  VGap(10),
                  FixedHeight(editing ? 136.0f : 64.0f, strip),
                  VGap(10),
                  pads};
    }

    // A card dropped on the column but not on a pad goes on the first empty pad.
    DropSpot spot;
    spot.kind = DropSpot::Kind::PadBank;
    spot.id = setlist != nullptr ? setlist->id : std::string();
    return DropTarget(std::move(spot), VScroll(Pad(0, 0, 6, 16, Col(column))));
}
} // namespace nanoq::ui
