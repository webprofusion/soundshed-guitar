// The fields every riff dialog shares (RiffForm.h), and the list a preset is chosen from in one
// (a Multi-Rig's second preset too).

#include "ui/performance/RiffForm.h"

#include "ui/UiText.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/FrameParts.h"
#include "ui/shell/Shell.h"

#include <algorithm>
#include <memory>
#include <string>
#include <utility>
#include <vector>

namespace nanoq::ui
{
using namespace riff_edit_detail;

std::shared_ptr<RiffForm> Shell::BuildRiffForm(std::shared_ptr<RiffEditDraft> draft, bool withSong)
{
    auto form = std::make_shared<RiffForm>();
    form->draft = draft;
    const std::weak_ptr<RiffForm> weak = form;
    // A name beside each field, or none where the fields need the room: each names itself.
    const bool narrow = ViewSize().x < 560.0f;
    const float labelWidth = narrow ? 0.0f : 84.0f;
    const auto labelled = [this, narrow, labelWidth](const char* text, Ptr field) {
        if (narrow)
        {
            return Row({std::move(field)});
        }

        auto label = std::make_shared<Text>(mTheme, TrUpper(text), 11.0f, Weight::SemiBold);
        label->Colour(mTheme.TextMuted());
        return Row({FixedWidth(labelWidth, label), std::move(field)});
    };
    const auto changed = [weak] {
        if (const auto f = weak.lock(); f && f->changed)
        {
            f->changed();
        }
    };
    const auto escape = [weak] {
        if (const auto f = weak.lock(); f && f->cancel)
        {
            f->cancel();
        }
    };

    // A text field that keeps the draft's own text up to date.
    const auto field = [&](const std::string& name, std::string RiffEditDraft::* member) {
        auto [element, input] = TextField(name, Font(Weight::Regular));
        input->set_text((*draft).*member);
        input->on_text = [draft, member, changed](std::string_view text) {
            (*draft).*member = std::string(text);
            changed();
        };
        input->on_escape = escape;
        return Middle(element);
    };

    auto favourite = std::make_shared<CheckBox>(mTheme, Tr("common.favourite"));
    favourite->Set(draft->favorite);
    favourite->onClick = [this, draft, changed, box = std::weak_ptr<CheckBox>(favourite)] {
        draft->favorite = !draft->favorite;

        if (const auto b = box.lock())
        {
            b->Set(draft->favorite);
            mSession.Repaint(*b);
        }

        changed();
    };

    // ── Categories and tags: a field that adds, over a row of what is set and what is suggested ──
    struct Strip
    {
        SlotPtr slot = MakeSlot();
        std::shared_ptr<el::basic_input_box> box;
        std::function<void()> fill;
    };

    const auto strip = [&](bool forCategories) {
        auto st = std::make_shared<Strip>();
        auto [element, box] =
            TextField(forCategories ? Tr("riffs.addCategory") : Tr("common.addTag"), Font(Weight::Regular));
        st->box = box;
        const std::weak_ptr<Strip> weakStrip = st;
        // Later: the chip clicked, or the field typed in, is still in its own event.
        const auto refill = [this, weakStrip, changed] {
            mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), weakStrip, changed] {
                const auto s = weakStrip.lock();

                if (alive.lock() && s)
                {
                    s->fill();
                    changed();
                    mSession.View().layout();
                    mSession.View().refresh();
                }
            });
        };
        const auto addTyped = [draft, forCategories, weakStrip, refill] {
            if (const auto s = weakStrip.lock())
            {
                AddItemsFromInput(forCategories ? draft->categories : draft->tags, s->box->get_utf8());
                s->box->set_text("");
                refill();
            }
        };
        st->box->on_enter = [addTyped](std::string_view) {
            addTyped();
            return true;
        };
        st->box->on_escape = escape;
        st->fill = [this, draft, forCategories, weakStrip, refill] {
            const auto s = weakStrip.lock();

            if (!s)
            {
                return;
            }

            const auto& items = forCategories ? draft->categories : draft->tags;
            std::vector<Ptr> chips;
            const auto add = [&](const std::string& label, bool set, std::function<void()> onClick) {
                auto chip = std::make_shared<Button>(mTheme, label, std::move(onClick), Button::Style::Flat);
                chip->Selected(set).TextSize(11.0f);
                chips.push_back(chip);
                chips.push_back(HGap(4));
            };

            for (const auto& item : items)
            {
                add(item + " \xC3\x97", true, [draft, forCategories, item, refill] {
                    auto& list = forCategories ? draft->categories : draft->tags;
                    list.erase(std::remove(list.begin(), list.end(), item), list.end());
                    refill();
                });
            }

            const auto suggestions = CollectSuggestions(mState.riffs, forCategories, items);
            const std::size_t most = items.size() < 4 ? 4 - items.size() : 1;

            for (std::size_t i = 0; i < suggestions.size() && i < most; ++i)
            {
                add("+ " + suggestions[i], false, [draft, forCategories, name = suggestions[i], refill] {
                    AddItemsFromInput(forCategories ? draft->categories : draft->tags, name);
                    refill();
                });
            }

            chips.push_back(Stretch());
            Fill(*s->slot, HScroll(Row(std::move(chips))));
        };
        st->fill();
        auto plus = std::make_shared<Button>(mTheme, "+", addTyped, Button::Style::Plain);
        plus->MinWidth(30).TextSize(12.0f).Height(32.0f);
        plus->AccessName(forCategories ? Tr("riffs.addCategory") : Tr("common.addTag"));
        return std::pair{
            st, Col({FixedHeight(32, Row({Middle(element), HGap(6), plus})), VGap(4), FixedHeight(32, st->slot)})};
    };

    auto [categories, categoryRows] = strip(true);
    auto [tags, tagRows] = strip(false);
    form->collect = [draft, categories = categories, tags = tags] {
        AddItemsFromInput(draft->categories, categories->box->get_utf8());
        AddItemsFromInput(draft->tags, tags->box->get_utf8());
    };

    // ── The preset to play it back through ──
    auto presetName = std::make_shared<Text>(mTheme, "", 12.0f);
    const auto small = [this](const std::string& text) {
        auto b = std::make_shared<Button>(mTheme, text, std::function<void()>{}, Button::Style::Plain);
        b->TextSize(11.0f).Height(32.0f);
        return b;
    };
    auto choose = small(Tr("common.choose2")), useActive = small(Tr("common.useActive")),
         clear = small(Tr("common.clear"));
    form->syncPreset = [this, draft, presetName, useActive = std::weak_ptr<Button>(useActive),
                        clear = std::weak_ptr<Button>(clear)] {
        presetName->Set(ResolvePresetDisplayName(mState, draft->presetId, draft->presetName));
        presetName->Colour(draft->presetId.empty() ? mTheme.TextMuted() : mTheme.Ink());
        mSession.Repaint(*presetName);

        if (const auto b = useActive.lock())
        {
            b->Enabled(!mState.activePresetId.empty() && draft->presetId != mState.activePresetId);
            mSession.Repaint(*b);
        }

        if (const auto b = clear.lock())
        {
            b->Enabled(!draft->presetId.empty());
            mSession.Repaint(*b);
        }
    };
    const auto setPreset = [draft, weak, changed](const std::string& id, const std::string& name) {
        draft->presetId = id;
        draft->presetName = id.empty() ? std::string{} : name;

        if (const auto f = weak.lock())
        {
            f->syncPreset();
        }

        changed();
    };
    choose->OnClick([this, draft, setPreset] {
        OpenPresetPicker(Tr("riffs.chooseRiffPreset"), Tr("riffs.noneUseActivePreset"), draft->presetId, setPreset);
    });
    useActive->OnClick([this, setPreset] {
        if (!mState.activePresetId.empty())
        {
            setPreset(mState.activePresetId, mState.activePreset ? mState.activePreset->name : std::string{});
        }
    });
    clear->OnClick([setPreset] { setPreset({}, {}); });
    form->syncPreset();

    auto& rows = form->rows;
    rows = {FixedHeight(38, labelled("common.title", Row({field(Tr("common.title"), &RiffEditDraft::title), HGap(8),
                                                          Middle(favourite)}))),
            VGap(4),
            FixedHeight(68, labelled("common.categories", categoryRows)),
            VGap(4),
            FixedHeight(68, labelled("common.tags", tagRows)),
            VGap(4),
            FixedHeight(38, labelled("common.notes", field(Tr("common.notes"), &RiffEditDraft::notes)))};

    if (withSong)
    {
        auto used = std::make_shared<CheckBox>(mTheme, Tr("common.used"));
        used->Set(draft->used);
        used->onClick = [this, draft, changed, box = std::weak_ptr<CheckBox>(used)] {
            draft->used = !draft->used;

            if (const auto b = box.lock())
            {
                b->Set(draft->used);
                mSession.Repaint(*b);
            }

            changed();
        };
        rows.push_back(VGap(4));
        rows.push_back(FixedHeight(38, labelled("common.used", Row({Middle(used), HGap(8),
                                                                    field(Tr("riffs.songOrProjectTitleOptional"),
                                                                          &RiffEditDraft::usedSongTitle)}))));
    }

    rows.push_back(VGap(4));

    if (narrow)
    {
        rows.push_back(FixedHeight(24, Row({Middle(presetName), Stretch()})));
        rows.push_back(FixedHeight(32, Row({choose, HGap(4), useActive, HGap(4), clear, Stretch()})));
    }
    else
    {
        rows.push_back(FixedHeight(32, labelled("common.preset", Row({Middle(presetName), HGap(8), choose, HGap(4),
                                                                      useActive, HGap(4), clear}))));
    }

    return form;
}

void Shell::OpenPresetPicker(const std::string& title, const std::string& none, const std::string& current,
                             std::function<void(const std::string& id, const std::string& name)> onChoose)
{
    auto list = MakeSlot();
    auto choose = [this, onChoose = std::move(onChoose)](const std::string& id, const std::string& name) {
        DismissOverlay();
        onChoose(id, name);
    };
    auto fill = [this, list, none, current, choose](const std::string& query) {
        std::vector<Ptr> rows;
        const auto add = [&](const std::string& id, const std::string& name, const std::string& shown) {
            auto button =
                std::make_shared<Button>(mTheme, shown, [choose, id, name] { choose(id, name); }, Button::Style::Flat);
            button->Selected(current == id).TextSize(12.0f);
            rows.push_back(FixedHeight(30, button));
            rows.push_back(VGap(4));
        };

        if (!none.empty())
        {
            add("", "", none);
        }

        for (const auto* p : FilterPresetsForRiff(mState.presetList, query))
        {
            const std::string name = p->name.empty() ? p->id : p->name;
            add(p->id, name, p->id == mState.activePresetId ? Tr("riffs.active", {{"label", name}}) : name);
        }

        Fill(*list, Col(std::move(rows)));
    };
    fill({});

    auto [element, search] = TextField(Tr("common.searchPresets"), Font(Weight::Regular));
    search->on_text = [this, fill](std::string_view text) {
        fill(std::string(text));
        mSession.View().layout();
        mSession.View().refresh();
    };
    search->on_escape = [this] { DismissOverlay(); };

    mNextOverlayInterrupts = true;
    ShowDialog({.title = title,
                .body = Col({FixedHeight(34, element), VGap(8), VScroll(Pad(0, 0, 12, 0, list))}),
                .width = 500.0f,
                .height = 480.0f,
                .padY = 14.0f,
                .stretch = true});
}
} // namespace nanoq::ui
