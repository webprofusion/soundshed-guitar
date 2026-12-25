// Choosing how an effect is presented: the header's split toggle between the standard controls
// and the effect's custom layouts (signalPath/layoutSwitch.ts), and the Effect layout popover it
// opens (layoutPicker.ts). Which layout shows is the shared client's decision
// (core/src/uiclient/EffectLayouts.h); a choice is the same app setting the web UI writes.

#include "ui/shell/Shell.h"

#include "ui/dialogs/DialogChrome.h"
#include "ui/effects/LayoutEditor.h"
#include "ui/effects/LayoutChoice.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/NodeLabels.h"
#include "ui/UiText.h"

#include <cstdio>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
std::string NowIso()
{
    return LayoutNowIso();
}

std::string BlendIdOf(const guitarfx::GraphNode& node)
{
    return LayoutBlendId(node);
}

std::string EntryName(const LayoutLibraryEntry& entry)
{
    return entry.layout.name.empty() ? std::string(Tr("layouts.unnamedLayout")) : entry.layout.name;
}

/// What a layout's name is shown as, read from the library at the time it is asked: "Standard
/// controls" for the standard ones, "(missing layout)" for one no longer there.
std::string LayoutDisplayName(const LayoutLibrary& library, const std::string& effectType, const std::string& blendId,
                              const std::string& layoutId)
{
    if (layoutId == kStandardLayoutId)
    {
        return Tr("common.standardControls");
    }

    for (const auto* entry : AvailableLayoutEntries(library, effectType, blendId))
    {
        if (entry->layoutId == layoutId)
        {
            return EntryName(*entry);
        }
    }

    return "(missing layout)";
}

/// The line under a layout's name (entryMetaText): what it draws and its size. A backdrop with
/// none of its own controls says it restyles the standard ones, rather than "0 controls".
std::string EntryMeta(const LayoutLibraryEntry& entry)
{
    const auto& layout = entry.layout;
    const auto count = layout.controls.size();
    std::string what = layout.useDefaultControls && count == 0
                           ? std::string(Tr("layouts.standardControlsRestyled"))
                           : std::to_string(count) + (count == 1 ? " control" : " controls");
    char size[48];
    std::snprintf(size, sizeof(size), " \xC2\xB7 %d\xC3\x97%d", static_cast<int>(std::round(layout.dimensions.width)),
                  static_cast<int>(std::round(layout.dimensions.height)));
    return what + size;
}

/// The popover's parts the keyword box changes as it is typed in, without rebuilding the popover
/// (which would take the box's focus): the scope's radios, and what Apply will read.
struct PickerLive
{
    std::string scope;
    std::string keyword;
    std::weak_ptr<CheckBox> effectType, preset, keywordScope;

    /// Moves the scope's radio dot to `next`.
    void ShowScope(const std::string& next)
    {
        scope = next;
        const std::pair<std::weak_ptr<CheckBox>, const char*> radios[] = {
            {effectType, "effectType"}, {preset, "preset"}, {keywordScope, "keyword"}};

        for (const auto& [weak, key] : radios)
        {
            if (const auto radio = weak.lock())
            {
                radio->Set(next == key);
            }
        }
    }
};
} // namespace

Ptr Shell::BuildLayoutChooser(const guitarfx::GraphNode& node, bool usingLayout, float& width)
{
    width = 0.0f;
    const auto blendId = BlendIdOf(node);
    const auto entries = AvailableLayoutEntries(mState.layouts.library, node.type, blendId);

    // With the layout editor on, the toggle is there for an effect with no layouts too, so a
    // first one can be made (the web UI's switch shows whenever the feature is on).
    const bool editing = IsFeatureEnabled(mState, Feature::EffectLayouts);

    if (!mState.layouts.loaded || (entries.empty() && !editing))
    {
        return nullptr;
    }

    const std::string nodeId = node.id;

    // The left half shows the standard controls in one tap, recorded at the scope of the rule
    // that chose the layout, as selectStandardControls does; lit while they show.
    auto standard = std::make_shared<IconButton>(mTheme, mIcons, "sliders", IconButton::Look::Chip);
    standard->Size(30, 26).IconSize(14).Lit(!usingLayout).Joined(IconButton::Join::Right);
    standard->AccessName(Tr("common.standardControls"));
    standard->Tooltip(usingLayout ? Tr("layouts.showTheStandardControls") : Tr("layouts.showingTheStandardControls"));
    standard->onClick = [this, nodeId] {
        const auto* target = SelectedNode();

        if (target == nullptr || target->id != nodeId || ResolveLayoutForNode(mState, *target) == nullptr)
        {
            return;
        }

        CloseOverlay();
        mSession.Commands().SetSetting(
            kLayoutPreferencesSetting,
            RulesWithLayoutChoice(mState.appSettings, mState, *target, std::string(kStandardLayoutId), NowIso()));
    };

    // The right half opens the picker. From the standard controls it comes up with a layout
    // already chosen, so going back to the layout is the picker's Apply away.
    auto custom = std::make_shared<IconButton>(mTheme, mIcons, "ui-layout", IconButton::Look::Chip);
    custom->Size(26, 26).IconSize(14).Caret(true).Lit(usingLayout).Joined(IconButton::Join::Left);
    custom->AccessName(usingLayout ? Tr("layouts.effectLayoutCustomLayoutChoose")
                                   : Tr("layouts.effectLayoutStandardControlsChoose"));
    custom->Tooltip(Tr("layouts.chooseALayout"));
    custom->onClick = [this, nodeId, usingLayout, weak = std::weak_ptr<IconButton>(custom)] {
        const auto self = weak.lock();
        const auto* target = SelectedNode();

        if (!self || target == nullptr || target->id != nodeId)
        {
            return;
        }

        LayoutPickerDraft draft;
        draft.nodeId = nodeId;
        draft.anchor = self->Bounds();

        if (!usingLayout)
        {
            const auto blend = BlendIdOf(*target);
            const auto list = AvailableLayoutEntries(mState.layouts.library, target->type, blend);
            const auto* fallback = DefaultLibraryLayout(mState.layouts.library, target->type, blend);
            const auto it = std::find_if(list.begin(), list.end(),
                                         [&](const auto* e) { return fallback != nullptr && &e->layout == fallback; });
            draft.layoutId =
                it != list.end() ? (*it)->layoutId : (list.empty() ? std::string() : list.front()->layoutId);
        }

        OpenLayoutPicker(draft);
    };

    width = metrics::Hit(30.0f) + metrics::Hit(38.0f);
    return Tight({standard, custom});
}

void Shell::OpenLayoutPicker(LayoutPickerDraft draft)
{
    const auto* node = SelectedNode();

    if (node == nullptr || node->id != draft.nodeId)
    {
        return;
    }

    const auto blendId = BlendIdOf(*node);
    const auto entries = AvailableLayoutEntries(mState.layouts.library, node->type, blendId);
    const auto context = LayoutContextForNode(mState, *node);
    const auto keys = LayoutLookupKeys(node->type, blendId);
    const auto selection =
        ResolveLayoutSelection(&mState.layouts.library, ParseLayoutPreferenceRules(mState.appSettings), context);
    const auto rules = LayoutRulesForKeys(mState.appSettings, keys);
    const auto suggestions = SuggestLayoutKeywords(context.matchText);
    const auto findEntry = [&entries](const std::string& id) -> const LayoutLibraryEntry* {
        const auto it = std::find_if(entries.begin(), entries.end(), [&](const auto* e) { return e->layoutId == id; });
        return it != entries.end() ? *it : nullptr;
    };

    if (draft.layoutId.empty())
    {
        const bool custom = selection.layoutId && findEntry(*selection.layoutId) != nullptr;
        draft.layoutId = custom ? *selection.layoutId : std::string(kStandardLayoutId);
    }

    if (!draft.keywordTyped && draft.keyword.empty() && !suggestions.empty())
    {
        draft.keyword = suggestions.front();
    }

    // The custom choice: the one chosen, else the one the drop-down shows (the first).
    const auto* chosenEntry = findEntry(draft.layoutId);
    const bool customChosen = chosenEntry != nullptr;
    const auto* shownEntry = customChosen ? chosenEntry : (entries.empty() ? nullptr : entries.front());

    const auto picture = [this](const EffectLayout& layout) -> std::shared_ptr<artist::image> {
        if (layout.thumbnailDataUrl.rfind("data:image/", 0) != 0)
        {
            return nullptr;
        }

        const auto bytes = ImageDataUrlBytes(layout.thumbnailDataUrl);
        return mRemoteImages.Find("thumb:" + std::to_string(std::hash<std::string>{}(layout.thumbnailDataUrl)), &bytes);
    };
    const auto describe = [&](LayoutChoice& choice, const LayoutLibraryEntry& entry) {
        choice.Content(EntryName(entry), EntryMeta(entry))
            .Picture(picture(entry.layout), "ui-layout")
            .Badge(entry.isFactory ? Tr("common.factory") : "");
    };

    // A change reopens the popover with it; posted, so the control that asked is not freed under it.
    const auto alive = std::weak_ptr<bool>(mAlive);
    const auto reopen = [this, alive](LayoutPickerDraft next) {
        mSession.View().post([this, alive, next] {
            if (!alive.expired())
            {
                OpenLayoutPicker(next);
            }
        });
    };

    const float width = std::min(340.0f, ViewSize().x - 16.0f);
    const float inner = width - 24.0f;
    auto live = std::make_shared<PickerLive>();
    live->scope = draft.scope;
    live->keyword = draft.keyword;
    // What the popover holds when it is reopened, with the keyword as it now reads.
    const auto current = [draft, live] {
        auto next = draft;
        next.scope = live->scope;
        next.keyword = live->keyword;
        next.keywordTyped = true;
        return next;
    };

    const auto sectionTitle = [this](const std::string& text) {
        auto t = std::make_shared<Text>(mTheme, Upper(text), 10.0f, Weight::SemiBold);
        t->Colour(mTheme.TextSecondary()).Tracking(0.1f).AccessHeading(3);
        return FixedHeight(16, t);
    };
    const auto note = [this, inner](const std::string& text, float& height) {
        auto p = std::make_shared<Paragraph>(mTheme, text, inner, 11.0f);
        p->Colour(mTheme.TextSecondary());
        // Measured off screen it can wrap a line short of what is drawn, so it is given at least
        // the lines its characters take at about 5.9 px each (MenuNote::Estimate's way).
        const float lines = std::ceil(static_cast<float>(text.size()) * 5.9f / inner);
        height = std::max(p->Height(), lines * (11.0f + 5.0f));
        return FixedHeight(height, p);
    };

    // ── Header (.layout-picker-header): the title, the effect it is for, and a close cross ──
    auto title = std::make_shared<Text>(mTheme, Tr("common.effectLayout"), 13.0f, Weight::SemiBold);
    title->Colour(mTheme.Text()).AccessHeading(2);
    auto subtitle = std::make_shared<Text>(mTheme, NodeDisplayName(mState, *node), 11.0f);
    subtitle->Colour(mTheme.TextSecondary());
    auto close = std::make_shared<CloseCross>(mTheme);
    close->onClick = [this] { CloseOverlay(); };
    constexpr float kHeaderHeight = 46.0f;
    auto header =
        Pad(12, 6, 6, 4,
            Row({Middle(Col({FixedHeight(18, title), VGap(2), FixedHeight(16, subtitle)})), Stretch(), Middle(close)}));

    // ── Tabs (.layout-picker-tabs): Layout, and Rules with how many there are ──
    const auto tab = [this, current, reopen](const std::string& label, bool rulesTab, bool active) {
        auto t = std::make_shared<UnderlineTab>(mTheme, label, active);
        t->onClick = [current, reopen, rulesTab, active] {
            if (!active)
            {
                auto next = current();
                next.rulesTab = rulesTab;
                next.listOpen = false;
                reopen(next);
            }
        };
        return t;
    };
    const float tabRow = metrics::Hit(28.0f, 40.0f);
    auto tabs = Pad(
        8, 0, 8, 0,
        Row({tab(Tr("common.layout"), false, !draft.rulesTab), HGap(4),
             tab(rules.empty() ? std::string(Tr("layouts.rules2")) : Tr("layouts.rules3", {{"count", rules.size()}}),
                 true, draft.rulesTab),
             Stretch()}));
    const auto rule = [this] { return FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>())); };

    // ── Body ──
    std::vector<Ptr> body;
    float bodyHeight = 0.0f;
    const auto add = [&body, &bodyHeight](Ptr part, float height) {
        body.push_back(FixedHeight(height, std::move(part)));
        bodyHeight += height;
    };
    const auto gap = [&body, &bodyHeight](float height) {
        body.push_back(VGap(height));
        bodyHeight += height;
    };

    // Apply, from its button or Enter in the keyword box.
    const auto apply = [this, draft, live] {
        const auto* target = SelectedNode();

        if (target == nullptr || target->id != draft.nodeId)
        {
            CloseOverlay();
            return;
        }

        std::string keyword = live->keyword;
        const auto first = keyword.find_first_not_of(" \t");
        const auto last = keyword.find_last_not_of(" \t");
        keyword = first == std::string::npos ? std::string() : keyword.substr(first, last - first + 1);

        if (live->scope == "keyword" && keyword.empty())
        {
            ShowToast(Tr("layouts.enterAMakeOrModel"), "", true);
            return;
        }

        const auto targetContext = LayoutContextForNode(mState, *target);

        if (live->scope == "preset" && targetContext.presetId.empty())
        {
            ShowToast(Tr("layouts.saveThePresetBeforePinning"), "", true);
            return;
        }

        LayoutPreferenceRule chosen;
        chosen.lookupKey = LayoutLookupKeys(targetContext.effectType, targetContext.blendId).front();
        chosen.scope = live->scope;
        chosen.layoutId = draft.layoutId;
        chosen.keyword = keyword;
        chosen.presetId = targetContext.presetId;
        chosen.presetName = mState.activePreset ? mState.activePreset->name : std::string();
        // The name is read now, from the library as it is: the popover's own list is long gone.
        const auto name =
            LayoutDisplayName(mState.layouts.library, targetContext.effectType, targetContext.blendId, draft.layoutId);
        mSession.Commands().SetSetting(kLayoutPreferencesSetting,
                                       RulesWithLayoutPreference(mState.appSettings, chosen, NowIso()));
        ShowToast(Tr("layouts.layoutSetTo", {{"blendId", name}}), "", false);
        CloseOverlay();
    };

    if (!draft.rulesTab)
    {
        float h = 0.0f;
        auto source = note(LayoutSourceNote(selection), h);
        add(source, h);
        gap(12);
        add(sectionTitle(Tr("common.layout")), 16);
        gap(6);

        const auto choose = [current, reopen](const std::string& id, bool closeList) {
            return [current, reopen, id, closeList] {
                auto next = current();
                next.layoutId = id;
                next.listOpen = closeList ? false : next.listOpen;
                reopen(next);
            };
        };

        // The pair (.layout-picker-option): the standard controls, or a custom layout.
        auto standard = std::make_shared<LayoutChoice>(mTheme, mIcons, LayoutChoice::Kind::Option);
        standard->Content(Tr("common.standardControls"), Tr("layouts.autoGeneratedKnobsAndSwitches"))
            .Picture(nullptr, "sliders")
            .Chosen(!customChosen);
        standard->onClick = choose(std::string(kStandardLayoutId), true);
        add(standard, LayoutChoice::kHeight);
        gap(4);

        if (shownEntry == nullptr)
        {
            auto none = std::make_shared<Text>(mTheme, Tr("layouts.noCustomLayoutsForThis"), 11.0f);
            none->Colour(mTheme.TextSecondary());
            add(Pad(32, 0, 0, 0, Middle(none)), 28);
        }
        else if (entries.size() == 1)
        {
            // With one layout there is nothing to pick between: the option is that layout.
            auto option = std::make_shared<LayoutChoice>(mTheme, mIcons, LayoutChoice::Kind::Option);
            describe(*option, *shownEntry);
            option->Chosen(customChosen);
            option->onClick = choose(shownEntry->layoutId, true);
            add(option, LayoutChoice::kHeight);
        }
        else
        {
            // Many: the option, and the drop-down that says which (.layout-picker-dropdown),
            // its list opening in place under it.
            auto option = std::make_shared<LayoutChoice>(mTheme, mIcons, LayoutChoice::Kind::Option);
            option->Content(Tr("common.customLayout"), Tr("layouts.layoutsAvailable", {{"count", entries.size()}}))
                .Picture(nullptr, "ui-layout")
                .Chosen(customChosen);
            option->onClick = choose(shownEntry->layoutId, false);
            add(option, LayoutChoice::kHeight);
            gap(4);

            auto trigger = std::make_shared<LayoutChoice>(mTheme, mIcons, LayoutChoice::Kind::Trigger);
            describe(*trigger, *shownEntry);
            trigger->Open(draft.listOpen);
            trigger->onClick = [current, reopen, open = draft.listOpen] {
                auto next = current();
                next.listOpen = !open;
                reopen(next);
            };
            add(Pad(25, 0, 0, 0, trigger), LayoutChoice::kHeight);

            if (draft.listOpen)
            {
                std::vector<Ptr> items;
                float itemsHeight = 8.0f;

                for (const auto* entry : entries)
                {
                    auto item = std::make_shared<LayoutChoice>(mTheme, mIcons, LayoutChoice::Kind::Item);
                    describe(*item, *entry);
                    item->Chosen(entry == shownEntry);
                    item->onClick = choose(entry->layoutId, true);
                    items.push_back(FixedHeight(LayoutChoice::kHeight, item));
                    items.push_back(VGap(2));
                    itemsHeight += LayoutChoice::kHeight + 2.0f;
                }

                gap(4);
                add(Pad(25, 0, 0, 0,
                        Over(Pad(4, 4, 4, 4, Col(items)),
                             el::share(Surface(mTheme.Text().opacity(0.03f), mTheme.Border(), 8.0f)))),
                    itemsHeight);
            }
        }

        gap(14);
        add(sectionTitle(Tr("layouts.rememberThisFor")), 16);
        gap(4);

        const auto scopeOption = [&](const std::string& scope, const std::string& label, bool enabled) {
            auto option = std::make_shared<CheckBox>(mTheme, label, 12.0f);
            option->Radio(true).Enabled(enabled);
            option->Set(live->scope == scope);
            option->onClick = [this, live, scope, enabled] {
                if (!enabled || live->scope == scope)
                {
                    return;
                }

                live->ShowScope(scope);
                mSession.View().refresh();
            };
            return option;
        };
        const bool hasPreset = !context.presetId.empty();
        const std::string presetName =
            mState.activePreset && !mState.activePreset->name.empty() ? mState.activePreset->name : context.presetId;
        auto effectScope = scopeOption("effectType", Tr("layouts.everyUseOfThisEffect"), true);
        auto presetScope = scopeOption("preset",
                                       hasPreset ? Tr("layouts.onlyThePreset", {{"presetId", presetName}})
                                                 : std::string(Tr("layouts.onlyThisPresetSaveThe")),
                                       hasPreset);
        auto keywordScope = scopeOption("keyword", Tr("layouts.ampsFxMatchingAKeyword"), true);
        live->effectType = effectScope;
        live->preset = presetScope;
        live->keywordScope = keywordScope;
        add(effectScope, 26);
        add(presetScope, 26);
        add(keywordScope, 26);

        // The keyword (.layout-picker-keyword): typing in it means matching by keyword.
        auto [keywordElement, box] = el::input_box("e.g. twin, ac30, rectifier", Font(Weight::Regular), 1.0f);
        box->set_text(draft.keyword);
        box->on_text = [this, live](std::string_view text) {
            live->keyword = std::string(text);

            if (live->scope != "keyword" && !live->keyword.empty())
            {
                live->ShowScope("keyword");
                mSession.View().refresh();
            }
        };
        box->on_enter = [this, alive, apply](std::string_view) {
            mSession.View().post([alive, apply] {
                if (!alive.expired())
                {
                    apply();
                }
            });
            return true;
        };
        gap(4);
        add(Pad(24, 0, 0, 0,
                Over(PadXY(9, 0, Middle(el::share(std::move(keywordElement)))),
                     el::share(Surface(mTheme.Input(), mTheme.Border(), 6.0f)))),
            30);

        // The make and model words the node's names suggest (.layout-picker-suggestion).
        if (!suggestions.empty())
        {
            std::vector<Ptr> chips;
            float used = 0.0f;

            for (const auto& keyword : suggestions)
            {
                const float w = std::max(40.0f, 7.0f * static_cast<float>(keyword.size()) + 18.0f);

                if (used + w > inner - 24.0f)
                {
                    break;
                }

                auto chip = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Chip);
                chip->Size(w, 22).Label(keyword, 10.5f);
                chip->onClick = [current, reopen, keyword] {
                    auto next = current();
                    next.scope = "keyword";
                    next.keyword = keyword;
                    reopen(next);
                };
                chips.push_back(chip);
                chips.push_back(HGap(5));
                used += w + 5.0f;
            }

            chips.push_back(Stretch());
            gap(6);
            add(Pad(24, 0, 0, 0, Row(chips)), metrics::Hit(22.0f, 36.0f));
        }
    }
    else if (rules.empty())
    {
        auto none = std::make_shared<Text>(mTheme, Tr("layouts.noSavedRulesForThis"), 11.0f);
        none->Colour(mTheme.TextSecondary());
        add(Middle(none), 24);
    }
    else
    {
        float h = 0.0f;
        auto order = note(Tr("layouts.mostSpecificRuleWinsPreset"), h);
        add(order, h);
        gap(8);

        for (const auto& saved : rules)
        {
            auto scope = std::make_shared<Text>(mTheme, LayoutRuleScopeLabel(saved), 11.5f, Weight::SemiBold);
            scope->Colour(mTheme.Text());
            auto target = std::make_shared<Text>(
                mTheme,
                "\xE2\x86\x92 " + LayoutDisplayName(mState.layouts.library, node->type, blendId, saved.layoutId),
                11.0f);
            target->Colour(mTheme.TextSecondary());
            auto remove = std::make_shared<IconButton>(mTheme, mIcons, "ui-close", IconButton::Look::Ghost);
            remove->Size(26, 26).IconSize(12).Ink(mTheme.TextSecondary());
            remove->AccessName(Tr("layouts.deleteRule"));
            remove->Tooltip(Tr("layouts.deleteRule"));
            remove->onClick = [this, current, reopen, id = saved.id] {
                const auto updated = RulesWithoutLayoutPreference(mState.appSettings, id);
                mState.appSettings[kLayoutPreferencesSetting] = updated;
                mSession.Commands().SetSetting(kLayoutPreferencesSetting, updated);
                auto next = current();
                next.rulesTab = true;
                reopen(next);
            };
            add(Over(Pad(8, 3, 4, 3,
                         Row({Stretch(Col({FixedHeight(17, scope), FixedHeight(16, target)})), HGap(6),
                              Middle(remove)})),
                     Rounded(mTheme.Text().opacity(0.05f), 6.0f, std::make_shared<el::element>())),
                42);
            gap(4);
        }
    }

    body.push_back(std::make_shared<el::element>());

    // ── Footer (.layout-picker-footer): the layout editor's way in, and Apply on the Layout tab ──
    std::vector<Ptr> footerRow;

    if (IsFeatureEnabled(mState, Feature::EffectLayouts) && !draft.rulesTab)
    {
        // Edit and Duplicate act on the custom layout the popover shows; New starts one of the
        // effect's controls. A factory layout is edited as a copy (LayoutEditor.cpp).
        const auto key = [this](const std::string& label, const std::string& tip, std::function<void()> run) {
            auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Chip);
            b->Size(static_cast<float>(label.size()) * 6.4f + 18.0f, 26).Label(label, 11.0f);
            b->Tooltip(tip);
            b->onClick = std::move(run);
            return Middle(b);
        };
        const auto open = [this, alive, nodeId = draft.nodeId](LayoutEditorStart start, std::string id) {
            return [this, alive, nodeId, start, id] {
                CloseOverlay();
                mSession.View().post([this, alive, nodeId, start, id] {
                    if (!alive.expired())
                    {
                        OpenLayoutEditor(nodeId, start, id);
                    }
                });
            };
        };

        if (shownEntry != nullptr)
        {
            footerRow.push_back(key(
                Tr("common.edit"), shownEntry->isFactory ? Tr("layouts.editACopyOfThis") : Tr("layouts.editThisLayout"),
                open(LayoutEditorStart::Edit, shownEntry->layoutId)));
            footerRow.push_back(HGap(4));
            footerRow.push_back(key(Tr("common.duplicate"), Tr("layouts.startANewLayoutFromThis"),
                                    open(LayoutEditorStart::Duplicate, shownEntry->layoutId)));
            footerRow.push_back(HGap(4));
        }

        footerRow.push_back(key(Tr("common.new"), Tr("layouts.designANewLayoutFor"), open(LayoutEditorStart::New, {})));
        footerRow.push_back(Stretch());
    }
    else
    {
        auto origin =
            std::make_shared<Text>(mTheme, draft.rulesTab ? std::string() : Tr("layouts.turnOnTheEffectLayout"), 10.0f);
        origin->Colour(mTheme.TextMuted());
        footerRow.push_back(Stretch(Middle(origin)));
    }

    if (!draft.rulesTab)
    {
        // .layout-picker-btn.is-primary: a small accent key, as the popover is small.
        auto applyButton = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
        applyButton->Size(72, 28).Label(Tr("common.apply"), 12.0f);
        applyButton->onClick = apply;
        footerRow.push_back(Middle(applyButton));
    }

    const float footerHeight = metrics::Hit(28.0f, 40.0f) + 16.0f;
    auto footer = Pad(12, 8, 12, 8, Row(footerRow));

    // As tall as it needs, the body scrolling when the window is shorter; under the toggle, or
    // over it where there is more room above.
    const auto view = ViewSize();
    const float chrome = kHeaderHeight + 1.0f + tabRow + 1.0f + 1.0f + footerHeight;
    const float natural = chrome + 12.0f + bodyHeight + 12.0f;
    const float below = view.y - draft.anchor.bottom - 6.0f - 8.0f;
    const float aboveRoom = draft.anchor.top - 6.0f - 8.0f;
    const bool above = below < natural && aboveRoom > below;
    const float height = std::min(natural, view.y - 16.0f);

    auto panel = Col({FixedHeight(kHeaderHeight, header), rule(), FixedHeight(tabRow, tabs), rule(),
                      VScroll(Pad(12, 12, 12, 12, Col(body))), rule(), FixedHeight(footerHeight, footer)});
    ShowPopover(panel, draft.anchor, width, height, above);
}
} // namespace nanoq::ui
