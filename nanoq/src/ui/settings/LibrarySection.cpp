// Settings > Library, as the web UI's settings-library.html: the Advanced tabs (Composite Effects,
// Blends and Effect Layouts) and the composite editor. The models and IRs themselves are managed
// on Tones > Models & IRs (library/ModelsIrsPage.h).

#include "ui/dialogs/DialogChrome.h"
#include "ui/library/ResourceBrowserParts.h"
#include "ui/presets/PresetDrag.h"
#include "ui/shell/Shell.h"

#include "dsp/EffectGuids.h"
#include "ui/UiText.h"
#include "uiclient/EffectLayouts.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/ResourceIndex.h"
#include "uiclient/Tone3000.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdio>

namespace nanoq::ui
{
namespace lm = guitarfx::uiclient::library_manager;

namespace
{
std::string LowercaseCopy(std::string s)
{
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

bool ContainsInsensitive(const std::string& haystack, const std::string& needleLower)
{
    return needleLower.empty() || LowercaseCopy(haystack).find(needleLower) != std::string::npos;
}

template <typename Fn> bool AnyNodeInState(const guitarfx::uiclient::ClientState& state, Fn&& pred)
{
    const auto checkGraph = [&pred](const guitarfx::SignalGraph& graph) {
        return std::any_of(graph.nodes.begin(), graph.nodes.end(), pred);
    };

    if (state.activePreset)
    {
        if (checkGraph(state.activePreset->graph))
        {
            return true;
        }

        for (const auto& scene : state.activePreset->scenes)
        {
            if (checkGraph(scene.graph))
            {
                return true;
            }
        }
    }

    return checkGraph(state.globalChain.preChainGraph) || checkGraph(state.globalChain.postChainGraph);
}

bool IsCompositeInUse(const guitarfx::uiclient::ClientState& state, const std::string& compositeId)
{
    const std::string prefixed = "composite:" + compositeId;
    const auto matches = [&](const std::string& type) { return type == compositeId || type == prefixed; };

    if (AnyNodeInState(state, [&](const guitarfx::GraphNode& node) { return matches(node.type); }))
    {
        return true;
    }

    for (const auto& other : state.composites)
    {
        if (other.id == compositeId)
        {
            continue;
        }

        if (std::any_of(other.innerEffectTypes.begin(), other.innerEffectTypes.end(), matches))
        {
            return true;
        }
    }

    return false;
}

bool IsBlendInUse(const guitarfx::uiclient::ClientState& state, const std::string& blendId)
{
    const auto nodeUsesBlend = [&](const guitarfx::GraphNode& node) {
        if (node.type != guitarfx::EffectGuids::kAmpNamBlend && node.type != "amp_nam_blend")
        {
            return false;
        }

        const auto it = node.config.find("blendId");
        return it != node.config.end() && it->second == blendId;
    };

    if (AnyNodeInState(state, nodeUsesBlend))
    {
        return true;
    }

    for (const auto& comp : state.composites)
    {
        if (std::find(comp.innerBlendIds.begin(), comp.innerBlendIds.end(), blendId) != comp.innerBlendIds.end())
        {
            return true;
        }
    }

    return false;
}

bool IsLayoutInUse(const guitarfx::uiclient::ClientState& state, const guitarfx::uiclient::LayoutLibraryEntry& entry)
{
    const auto rules = guitarfx::uiclient::ParseLayoutPreferenceRules(state.appSettings);

    for (const auto& rule : rules)
    {
        if (rule.layoutId == entry.layoutId)
        {
            return true;
        }
    }

    if (entry.isDefault)
    {
        const auto& effectType = entry.layout.effectType;
        const auto& blendId = entry.layout.blendId;
        const auto nodeUsesLayout = [&](const guitarfx::GraphNode& node) {
            if (node.type != effectType)
            {
                return false;
            }

            if (!blendId.empty())
            {
                const auto it = node.config.find("blendId");

                if (it == node.config.end() || it->second != blendId)
                {
                    return false;
                }
            }

            return true;
        };

        if (AnyNodeInState(state, nodeUsesLayout))
        {
            return true;
        }
    }

    return false;
}
} // namespace

Ptr Shell::BuildLibraryAdvancedSection(float textWidth)
{
    using guitarfx::uiclient::Feature;
    using guitarfx::uiclient::IsFeatureEnabled;

    auto& ui = mLibraryManager;
    std::vector<Ptr> column;

    // Only show sub-tabs whose feature flag is enabled, matching the web UI's settings/features.ts.
    struct SubTab
    {
        int id; // 0 = composites, 1 = blends, 2 = layouts
        std::string label;
    };

    std::vector<SubTab> tabs;

    if (IsFeatureEnabled(mState, Feature::CompositeEffects))
    {
        tabs.push_back({0, Tr("common.compositeEffects")});
    }

    if (IsFeatureEnabled(mState, Feature::BlendTools))
    {
        tabs.push_back({1, Tr("library.blends")});
    }

    if (IsFeatureEnabled(mState, Feature::EffectLayouts))
    {
        tabs.push_back({2, Tr("common.effectLayouts")});
    }

    if (tabs.empty())
    {
        auto empty = std::make_shared<Text>(mTheme, Tr("library.enableCompositeEffectsBlendTools"), 11.5f);
        empty->Colour(mTheme.TextMuted());
        return Rounded(mTheme.Card(), 8.0f, Pad(16, 14, 16, 14, FixedHeight(36, Middle(empty))));
    }

    int selectedIdx = 0;

    for (std::size_t i = 0; i < tabs.size(); ++i)
    {
        if (tabs[i].id == mLibraryAdvancedTab)
        {
            selectedIdx = static_cast<int>(i);
            break;
        }
    }

    mLibraryAdvancedTab = tabs[static_cast<std::size_t>(selectedIdx)].id;

    std::vector<std::string> tabLabels;

    for (const auto& t : tabs)
    {
        tabLabels.push_back(t.label);
    }

    auto switcher = std::make_shared<Segmented>(mTheme, std::move(tabLabels), 130.0f);
    switcher->Select(selectedIdx);
    switcher->onSelect = [this, tabs](int index) {
        if (index >= 0 && static_cast<std::size_t>(index) < tabs.size())
        {
            mLibraryAdvancedTab = tabs[static_cast<std::size_t>(index)].id;
            mLibraryManager.advancedQuery.clear();

            if (mLibraryManager.advancedSearchBox)
            {
                mLibraryManager.advancedSearchBox->set_text("");
            }

            Mark(kPage);
        }
    };
    column.push_back(FixedHeight(30, Row({FixedWidth(static_cast<float>(tabs.size()) * 132.0f, switcher), Stretch()})));
    column.push_back(VGap(12));

    if (!ui.advancedSearchBox)
    {
        auto [element, box] = el::input_box(Tr("library.search"), Font(Weight::Regular), 1.0f);
        ui.advancedSearchBox = box;
        ui.advancedSearchElement = el::share(std::move(element));
        ui.advancedSearchBox->on_text = [this](std::string_view typed) {
            mLibraryManager.advancedQuery = std::string(typed);

            if (mLibraryManager.advancedResults)
            {
                Fill(*mLibraryManager.advancedResults, BuildLibraryAdvancedResults(mLibraryManager.textWidth));
                mSession.View().layout();
                mSession.View().refresh();
            }
        };
        ui.advancedSearchBox->on_enter = [this](std::string_view typed) {
            mLibraryManager.advancedQuery = std::string(typed);

            if (mLibraryManager.advancedResults)
            {
                Fill(*mLibraryManager.advancedResults, BuildLibraryAdvancedResults(mLibraryManager.textWidth));
                mSession.View().layout();
                mSession.View().refresh();
            }

            return true;
        };
    }

    auto search =
        Over(PadXY(10, 0, Middle(ui.advancedSearchElement)), el::share(Surface(mTheme.Input(), mTheme.Border(), 6.0f)));

    if (mLibraryAdvancedTab == 0)
    {
        auto newBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        newBtn->Size(118, 32).Label(Tr("common.newComposite"), 11.5f);
        newBtn->onClick = [this] { StartNewComposite(); };

        auto fromChainBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        fromChainBtn->Size(124, 32).Label(Tr("library.savePresetAs"), 11.5f);
        fromChainBtn->Tooltip(Tr("library.saveTheCurrentPresetsSignal"));
        fromChainBtn->onClick = [this] { SaveCurrentPresetAsComposite(); };

        column.push_back(FixedHeight(32, Row({Stretch(search, 1.0), HGap(8), newBtn, HGap(6), fromChainBtn})));
    }
    else
    {
        column.push_back(FixedHeight(32, search));
    }

    column.push_back(VGap(10));

    ui.textWidth = textWidth;
    ui.advancedResults = MakeSlot();
    Fill(*ui.advancedResults, BuildLibraryAdvancedResults(textWidth));
    column.push_back(ui.advancedResults);

    return Rounded(mTheme.Card(), 8.0f, Pad(16, 14, 16, 14, Col(column)));
}

Ptr Shell::BuildLibraryAdvancedResults(float textWidth)
{
    auto& ui = mLibraryManager;
    const std::string queryLower = LowercaseCopy(ui.advancedQuery);
    std::vector<Ptr> rows;
    const auto text = [this](const std::string& value, float size, el::color colour, Weight weight = Weight::Regular) {
        auto t = std::make_shared<Text>(mTheme, value, size, weight);
        t->Colour(colour);
        return t;
    };
    const auto rule = [this] { return FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>())); };
    const auto titleRow = [&](const std::string& name, bool used) {
        std::vector<Ptr> cells{text(name, 12.5f, mTheme.Text(), Weight::SemiBold)};

        if (used)
        {
            auto pill = text(TrUpper("common.inUse2"), 9.0f, mTheme.Accent(), Weight::SemiBold);
            pill->Fixed(true);
            cells.push_back(HGap(8));
            cells.push_back(pill);
        }

        cells.push_back(Stretch());
        return FixedHeight(18, Row(cells));
    };
    const auto deleteButton = [this](bool used, std::function<void()> onConfirm) {
        auto del = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        del->Size(68, 26).Label(Tr("common.delete"), 11.0f).Disabled(used);
        del->Tooltip(used ? Tr("composites.inUseRemoveFromPresets") : Tr("common.delete"));
        del->onClick = std::move(onConfirm);
        return del;
    };

    const auto nameLess = [](const std::string& a, const std::string& b) {
        return LowercaseCopy(a) < LowercaseCopy(b);
    };

    if (mLibraryAdvancedTab == 0)
    {
        // Composite Effects
        std::vector<const guitarfx::uiclient::CompositeSummary*> filtered;

        for (const auto& c : mState.composites)
        {
            if (ContainsInsensitive(c.name + " " + c.category + " " + c.description, queryLower))
            {
                filtered.push_back(&c);
            }
        }

        std::sort(filtered.begin(), filtered.end(), [&](const auto* a, const auto* b) {
            const std::string& na = a->name.empty() ? a->id : a->name;
            const std::string& nb = b->name.empty() ? b->id : b->name;

            if (LowercaseCopy(na) != LowercaseCopy(nb))
            {
                return nameLess(na, nb);
            }

            return a->id < b->id;
        });

        if (filtered.empty())
        {
            rows.push_back(FixedHeight(44, Middle(text(queryLower.empty() ? Tr("library.noCompositeEffectsDefinedYet")
                                                                          : Tr("library.noCompositeEffectsMatchYour"),
                                                       11.5f, mTheme.TextMuted()))));
        }

        for (const auto* c : filtered)
        {
            const bool used = IsCompositeInUse(mState, c->id);
            const std::size_t resCount = c->definition.exposedResources.size();
            std::string meta = Tr(
                "library.effectsParams",
                {{"category", (c->category.empty() ? std::string("custom") : c->category)},
                 {"effectCount", c->effectCount},
                 {"paramCount", c->paramCount},
                 {"resCount", (resCount > 0 ? (Tr("library.resources", {{"resCount", resCount}})) : std::string())}});
            std::vector<Ptr> info{titleRow(c->name, used), FixedHeight(16, text(meta, 11.0f, mTheme.TextSecondary()))};

            if (!c->description.empty())
            {
                info.push_back(FixedHeight(16, text(c->description, 10.5f, mTheme.TextMuted())));
            }

            const std::string id = c->id;
            const std::string name = c->name;
            auto editBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            editBtn->Size(56, 26).Label(Tr("common.edit"), 11.0f);
            editBtn->onClick = [this, id] { OpenCompositeForEdit(id); };

            auto cloneBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            cloneBtn->Size(60, 26).Label(Tr("common.clone"), 11.0f);
            cloneBtn->onClick = [this, id] { CloneComposite(id); };

            auto del = deleteButton(used, [this, id, name] {
                OpenConfirm(Tr("library.deleteCompositeEffect"),
                            Tr("common.deleteThisCannotBeUndone", {{"riffTitle", name}}), Tr("common.delete"),
                            [this, id] { mSession.Commands().DeleteCompositeDefinition(id); });
            });
            rows.push_back(Pad(0, 6, 0, 6,
                               Row({Stretch(Col(info), 1.0), HGap(8), Middle(editBtn), HGap(6), Middle(cloneBtn),
                                    HGap(6), Middle(del)})));
            rows.push_back(rule());
        }
    }
    else if (mLibraryAdvancedTab == 1)
    {
        // Blends
        std::vector<const guitarfx::uiclient::BlendSummary*> filtered;

        for (const auto& b : mState.blends)
        {
            if (ContainsInsensitive(b.name + " " + b.category + " " + b.toneGroupTitle, queryLower))
            {
                filtered.push_back(&b);
            }
        }

        std::sort(filtered.begin(), filtered.end(), [&](const auto* a, const auto* b) {
            const std::string& na = a->name.empty() ? a->id : a->name;
            const std::string& nb = b->name.empty() ? b->id : b->name;

            if (LowercaseCopy(na) != LowercaseCopy(nb))
            {
                return nameLess(na, nb);
            }

            return a->id < b->id;
        });

        if (filtered.empty())
        {
            rows.push_back(FixedHeight(44, Middle(text(queryLower.empty() ? Tr("blends.noBlendsDefinedYet")
                                                                          : Tr("blends.noBlendsMatchYourSearch"),
                                                       11.5f, mTheme.TextMuted()))));
        }

        for (const auto* b : filtered)
        {
            const bool used = IsBlendInUse(mState, b->id);
            std::string meta = Tr("library.modelsParams",
                                  {{"factory", (b->factory ? std::string(Tr("common.factory2")) : std::string())},
                                   {"category", (b->category.empty() ? std::string("amp") : b->category)},
                                   {"modelCount", b->modelCount},
                                   {"count", b->parameters.size()},
                                   {"blendMode", b->blendMode}});
            std::vector<Ptr> info{titleRow(b->name.empty() ? b->id : b->name, used),
                                  FixedHeight(16, text(meta, 11.0f, mTheme.TextSecondary()))};

            if (!b->toneGroupTitle.empty())
            {
                info.push_back(FixedHeight(16, text(b->toneGroupTitle, 10.5f, mTheme.TextMuted())));
            }

            std::vector<Ptr> rowCells{Stretch(Col(info), 1.0)};

            if (!b->factory)
            {
                const std::string id = b->id;
                const std::string name = b->name.empty() ? b->id : b->name;
                auto del = deleteButton(used, [this, id, name] {
                    OpenConfirm(Tr("common.deleteBlend"), Tr("blends.deleteBlendThisCannotBe", {{"original", name}}),
                                Tr("common.delete"), [this, id] { mSession.Commands().DeleteBlendDefinition(id); });
                });
                rowCells.push_back(HGap(12));
                rowCells.push_back(Middle(del));
            }

            rows.push_back(Pad(0, 6, 0, 6, Row(rowCells)));
            rows.push_back(rule());
        }
    }
    else
    {
        // Effect Layouts
        std::vector<const guitarfx::uiclient::LayoutLibraryEntry*> filtered;

        for (const auto& [key, entries] : mState.layouts.library.byEffectType)
        {
            for (const auto& entry : entries)
            {
                const auto& l = entry.layout;
                const auto* info = mState.FindEffectType(l.effectType);
                const std::string effectName = info != nullptr ? info->name : l.effectType;

                if (ContainsInsensitive(key + " " + l.name + " " + l.effectType + " " + effectName, queryLower))
                {
                    filtered.push_back(&entry);
                }
            }
        }

        std::sort(filtered.begin(), filtered.end(), [&](const auto* a, const auto* b) {
            const std::string na = a->layout.name.empty() ? std::string("(Unnamed)") : a->layout.name;
            const std::string nb = b->layout.name.empty() ? std::string("(Unnamed)") : b->layout.name;

            if (LowercaseCopy(na) != LowercaseCopy(nb))
            {
                return nameLess(na, nb);
            }

            return a->layoutId < b->layoutId;
        });

        if (filtered.empty())
        {
            rows.push_back(FixedHeight(44, Middle(text(queryLower.empty() ? Tr("library.noEffectLayoutsDefinedYet")
                                                                          : Tr("layouts.noLayoutsMatchYourSearch"),
                                                       11.5f, mTheme.TextMuted()))));
        }

        for (const auto* entry : filtered)
        {
            const auto& l = entry->layout;
            const auto* info = mState.FindEffectType(l.effectType);
            const std::string effectName = info != nullptr ? info->name : l.effectType;
            const std::string layoutName = l.name.empty() ? std::string("(Unnamed)") : l.name;
            const bool used = IsLayoutInUse(mState, *entry);
            char dims[48];
            std::snprintf(dims, sizeof(dims), "%d\xC3\x97%d", static_cast<int>(std::round(l.dimensions.width)),
                          static_cast<int>(std::round(l.dimensions.height)));
            std::string meta =
                Tr("library.controls",
                   {{"effectName", effectName},
                    {"blendId", (l.blendId.empty() ? std::string() : Tr("common.blend2", {{"blendId", l.blendId}}))},
                    {"count", l.controls.size()},
                    {"dims", dims},
                    {"isDefault", (entry->isDefault ? Tr("library.default") : "")},
                    {"isFactory", (entry->isFactory ? Tr("common.factory3") : "")}});
            std::vector<Ptr> col{titleRow(layoutName, used),
                                 FixedHeight(16, text(meta, 11.0f, mTheme.TextSecondary()))};

            std::vector<Ptr> rowCells{Stretch(Col(col), 1.0)};

            if (!entry->isFactory)
            {
                const std::string effectType = l.effectType;
                const std::string blendId = l.blendId;
                const std::string layoutId = entry->layoutId;
                auto del = deleteButton(used, [this, effectType, blendId, layoutId, layoutName] {
                    OpenConfirm(Tr("common.deleteLayout"),
                                Tr("common.deleteLayoutThisCannotBe", {{"name", layoutName}}), Tr("common.delete"),
                                [this, effectType, blendId, layoutId] {
                                    mSession.Commands().DeleteEffectLayout(effectType, blendId, layoutId);
                                });
                });
                rowCells.push_back(HGap(12));
                rowCells.push_back(Middle(del));
            }

            rows.push_back(Pad(0, 6, 0, 6, Row(rowCells)));
            rows.push_back(rule());
        }
    }

    (void)textWidth;
    return Col(rows);
}

// ── Preset-Backed Composite Effect Editor ────────────────────────────────────

namespace
{
std::string FormatCompactDouble(double v)
{
    char buf[32];
    std::snprintf(buf, sizeof(buf), "%.4g", v);
    return buf;
}

std::string JoinTags(const std::vector<std::string>& tags)
{
    std::string out;

    for (std::size_t i = 0; i < tags.size(); ++i)
    {
        if (i > 0)
        {
            out += ", ";
        }

        out += tags[i];
    }

    return out;
}

std::vector<std::string> SplitTags(const std::string& raw)
{
    std::vector<std::string> out;
    std::size_t pos = 0;

    while (pos < raw.size())
    {
        const std::size_t comma = raw.find(',', pos);
        std::string part = raw.substr(pos, comma == std::string::npos ? std::string::npos : comma - pos);
        const auto first = part.find_first_not_of(" \t\r\n");

        if (first != std::string::npos)
        {
            const auto last = part.find_last_not_of(" \t\r\n");
            out.push_back(part.substr(first, last - first + 1));
        }

        if (comma == std::string::npos)
        {
            break;
        }

        pos = comma + 1;
    }

    return out;
}
} // namespace

void Shell::StartNewComposite()
{
    ConfirmDiscardThen(Tr("settings.newComposite"), [this] {
        mCompositeEditorTab = 0;
        mSession.Commands().NewComposite();
        ShowPage(Page::Chain);
        Mark(kPage | kChain);
    });
}

void Shell::OpenCompositeForEdit(const std::string& id)
{
    ConfirmDiscardThen(Tr("common.edit"), [this, id] {
        mCompositeEditorTab = 0;
        mSession.Commands().OpenCompositeForEdit(id);
        ShowPage(Page::Chain);
        Mark(kPage | kChain);
    });
}

void Shell::CloneComposite(const std::string& id)
{
    ConfirmDiscardThen(Tr("common.clone"), [this, id] {
        mCompositeEditorTab = 0;
        mSession.Commands().CloneComposite(id);
        ShowPage(Page::Chain);
        Mark(kPage | kChain);
    });
}

void Shell::SaveCurrentPresetAsComposite()
{
    if (!mState.activePreset)
    {
        ShowToast(Tr("common.noActivePreset"), Tr("composites.loadOrBuildASignal"), true);
        return;
    }

    const auto& srcGraph =
        !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph : mState.activePreset->graph;
    int effectCount = 0;

    for (const auto& n : srcGraph.nodes)
    {
        if (n.type != guitarfx::kNodeTypeInput && n.type != guitarfx::kNodeTypeOutput)
        {
            ++effectCount;
        }
    }

    if (effectCount == 0)
    {
        ShowToast(Tr("composites.signalChainIsEmpty"), Tr("composites.addAtLeastOneEffect"), true);
        return;
    }

    guitarfx::CompositeEffectDefinition meta;
    const bool alreadyComp = mState.activePreset->composite.has_value();
    meta.id = alreadyComp ? mState.activePreset->id : std::string();
    meta.name = alreadyComp ? mState.activePreset->name
                            : (mState.activePreset->name.empty()
                                   ? Tr("composites.newCompositeEffect")
                                   : (Tr("common.composite", {{"name", mState.activePreset->name}})));
    meta.category = alreadyComp ? mState.activePreset->composite->effectCategory : "channel";
    meta.description = mState.activePreset->description;
    meta.author = mState.activePreset->author;
    meta.tags = mState.activePreset->tags;

    if (alreadyComp)
    {
        meta.exposedParams = mState.activePreset->composite->exposedParams;
        meta.exposedResources = mState.activePreset->composite->exposedResources;
    }

    mCompositeEditorTab = 1;
    mSession.Commands().SaveActiveAsComposite(meta, !alreadyComp);
    OpenCompositeEditorSettings();
    ShowToast(Tr("composites.savedAsCompositeEffect"), meta.name, false);
}

void Shell::SaveActiveCompositePreset(bool saveAsNew)
{
    if (!mState.activePreset || !mState.activePreset->composite.has_value())
    {
        return;
    }

    const auto& preset = *mState.activePreset;
    const auto& spec = *preset.composite;

    std::set<std::string> seenParams;

    for (const auto& ep : spec.exposedParams)
    {
        if (ep.paramId.empty())
        {
            ShowToast(Tr("library.cannotSaveComposite"), Tr("composites.everyExposedParameterNeedsA"), true);
            return;
        }

        if (!seenParams.insert(ep.paramId).second)
        {
            ShowToast(Tr("library.cannotSaveComposite"),
                      Tr("library.duplicateExposedParameterId", {{"paramId", ep.paramId}}), true);
            return;
        }
    }

    std::set<std::string> seenRes;

    for (const auto& er : spec.exposedResources)
    {
        if (er.resourceId.empty())
        {
            ShowToast(Tr("library.cannotSaveComposite"), Tr("composites.everyExposedResourceNeedsA"), true);
            return;
        }

        if (!seenRes.insert(er.resourceId).second)
        {
            ShowToast(Tr("library.cannotSaveComposite"),
                      Tr("library.duplicateExposedResourceId", {{"resourceId", er.resourceId}}), true);
            return;
        }
    }

    guitarfx::CompositeEffectDefinition meta;
    meta.id = saveAsNew ? std::string() : preset.id;
    meta.name = preset.name.empty() ? Tr("common.untitled") : preset.name;
    meta.category = spec.effectCategory.empty() ? "channel" : spec.effectCategory;
    meta.description = preset.description;
    meta.author = preset.author;
    meta.tags = preset.tags;
    meta.exposedParams = spec.exposedParams;
    meta.exposedResources = spec.exposedResources;

    mSession.Commands().SaveActiveAsComposite(meta, saveAsNew);
    ShowToast(Tr("common.compositeSaved"), meta.name, false);
}

void Shell::OpenCompositeEditorSettings()
{
    mCompositeEditorTab = 1;
    ShowPage(Page::Effect);
    Mark(kPage | kChain);
}

Ptr Shell::BuildMainEffectView()
{
    if (!mState.activePreset || !mState.activePreset->composite.has_value())
    {
        mCompositeEditorTab = 0;
        return BuildEffectPage();
    }

    if (mCompositeEditorTab == 1)
    {
        const float width = std::max(520.0f, ViewSize().x - (mWide ? 110.0f : 48.0f));
        return Dressed(
            mTheme, mTheme.Background(), &Backdrops::main,
            VScroll(Pad(20, 14, 20, 14,
                        Rounded(mTheme.Card(), 8.0f, Pad(16, 14, 16, 14, BuildCompositeEditorView(width - 72.0f))))));
    }

    return BuildEffectPage();
}

void Shell::OpenCompositeLayoutDesigner()
{
    if (!mState.activePreset || !mState.activePreset->composite.has_value())
    {
        return;
    }

    const std::string& id = mState.activePreset->id;
    const bool inLibrary =
        std::any_of(mState.composites.begin(), mState.composites.end(), [&](const auto& c) { return c.id == id; });

    if (!inLibrary)
    {
        ShowToast(Tr("composites.saveCompositeFirst"), Tr("composites.saveTheCompositeSoIts"), true);
        return;
    }

    const std::string effectType = "composite:" + id;
    const auto entries = guitarfx::uiclient::AvailableLayoutEntries(mState.layouts.library, effectType, {});
    const guitarfx::uiclient::LayoutLibraryEntry* chosen = nullptr;

    for (const auto* e : entries)
    {
        if (e->isDefault)
        {
            chosen = e;
            break;
        }
    }

    if (chosen == nullptr && !entries.empty())
    {
        chosen = entries.front();
    }

    if (chosen != nullptr)
    {
        OpenLayoutEditorForEffectType(effectType, LayoutEditorStart::Edit, chosen->layoutId);
    }
    else
    {
        OpenLayoutEditorForEffectType(effectType, LayoutEditorStart::New);
    }
}

Ptr Shell::BuildCompositeEditorView(float textWidth)
{
    if (!mState.activePreset || !mState.activePreset->composite.has_value())
    {
        return VGap(0);
    }

    const auto& preset = *mState.activePreset;
    const auto& spec = *preset.composite;
    const auto& graph = !preset.scenes.empty() ? preset.scenes.front().graph : preset.graph;

    const auto text = [this](const std::string& value, float size, el::color colour, Weight weight = Weight::Regular) {
        auto t = std::make_shared<Text>(mTheme, value, size, weight);
        t->Colour(colour);
        return t;
    };
    const auto rule = [this] { return FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>())); };
    const auto fieldRow = [&](const std::string& label, const std::string& value, const std::string& placeholder,
                              std::function<void(el::rect)> onClick) {
        auto lbl = FixedWidth(92, Middle(text(label, 11.5f, mTheme.TextSecondary())));
        auto btn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        btn->Size(std::max(180.0f, textWidth - 130.0f), 26).Label(value.empty() ? placeholder : value, 11.5f);
        btn->onClick = [btnPtr = btn.get(), cb = std::move(onClick)] { cb(btnPtr->Bounds()); };
        return FixedHeight(30, Row({lbl, HGap(8), Middle(btn), Stretch()}));
    };

    std::vector<Ptr> col;

    auto heading = text(Tr("common.composite2", {{"name", preset.name}}), 13.5f, mTheme.Text(), Weight::SemiBold);
    auto layoutBtn = std::make_shared<IconButton>(mTheme, mIcons, "ui-layout", IconButton::Look::Boxed);
    layoutBtn->Size(82, 26).Label(Tr("common.design"), 11.0f);
    layoutBtn->Tooltip(Tr("effects.designACustomLayoutFor"));
    layoutBtn->onClick = [this] { OpenCompositeLayoutDesigner(); };

    col.push_back(FixedHeight(32, Row({Middle(heading), Stretch(), Middle(layoutBtn)})));
    col.push_back(VGap(8));
    col.push_back(rule());
    col.push_back(VGap(10));

    col.push_back(fieldRow(Tr("common.name"), preset.name, Tr("library.compositeName"), [this](el::rect) {
        if (!mState.activePreset || !mState.activePreset->composite)
        {
            return;
        }

        OpenPrompt(Tr("library.compositeName"), mState.activePreset->name, Tr("common.set"),
                   {.placeholder = Tr("common.effectName")}, [this](const std::string& val) {
                       if (mState.activePreset && mState.activePreset->composite && !val.empty())
                       {
                           mSession.Commands().UpdateActiveCompositeSpec(*mState.activePreset->composite, val);
                       }
                   });
    }));

    static const std::vector<std::pair<std::string, std::string>> kCategories{
        {"channel", Tr("common.channelStrip")}, {"amp", Tr("common.amplifier")},
        {"cab", Tr("common.cabinet")},          {"dynamics", Tr("common.dynamics")},
        {"eq", Tr("common.equalizer")},         {"modulation", Tr("common.modulation")},
        {"delay", Tr("common.delay")},          {"reverb", Tr("common.reverb")},
        {"utility", Tr("common.utility")}};
    std::string catLabel = spec.effectCategory.empty() ? Tr("common.channelStrip") : spec.effectCategory;

    for (const auto& [k, lbl] : kCategories)
    {
        if (k == spec.effectCategory)
        {
            catLabel = lbl;
        }
    }

    col.push_back(fieldRow(Tr("common.fxCategory"), catLabel, Tr("common.category"), [this](el::rect anchor) {
        std::vector<MenuItem> items;

        for (const auto& [k, lbl] : kCategories)
        {
            items.push_back({lbl,
                             mState.activePreset && mState.activePreset->composite &&
                                 mState.activePreset->composite->effectCategory == k,
                             false, [this, k] {
                                 if (mState.activePreset && mState.activePreset->composite)
                                 {
                                     auto next = *mState.activePreset->composite;
                                     next.effectCategory = k;
                                     mSession.Commands().UpdateActiveCompositeSpec(next);
                                 }
                             }});
        }

        OpenDropdown(anchor, std::move(items), 160.0f);
    }));

    col.push_back(
        fieldRow(Tr("common.description"), preset.description, Tr("library.optionalDescription"), [this](el::rect) {
            if (!mState.activePreset || !mState.activePreset->composite)
            {
                return;
            }

            OpenPrompt(Tr("common.description"), mState.activePreset->description, Tr("common.set"),
                       {.placeholder = Tr("common.description"), .allowEmpty = true}, [this](const std::string& val) {
                           if (mState.activePreset && mState.activePreset->composite)
                           {
                               mSession.Commands().UpdateActiveCompositeSpec(*mState.activePreset->composite, {}, val);
                           }
                       });
        }));

    col.push_back(fieldRow(Tr("common.author"), preset.author, Tr("library.optionalAuthor"), [this](el::rect) {
        if (!mState.activePreset || !mState.activePreset->composite)
        {
            return;
        }

        OpenPrompt(Tr("common.author"), mState.activePreset->author, Tr("common.set"),
                   {.placeholder = Tr("common.authorName"), .allowEmpty = true}, [this](const std::string& val) {
                       if (mState.activePreset && mState.activePreset->composite)
                       {
                           mSession.Commands().UpdateActiveCompositeSpec(*mState.activePreset->composite, {}, {}, val);
                       }
                   });
    }));

    col.push_back(
        fieldRow(Tr("common.tags"), JoinTags(preset.tags), Tr("library.commaSeparatedTags"), [this](el::rect) {
            if (!mState.activePreset || !mState.activePreset->composite)
            {
                return;
            }

            OpenPrompt(Tr("common.tags"), JoinTags(mState.activePreset->tags), Tr("common.set"),
                       {.placeholder = "tag1, tag2", .allowEmpty = true}, [this](const std::string& val) {
                           if (mState.activePreset && mState.activePreset->composite)
                           {
                               auto tags = SplitTags(val);
                               mSession.Commands().UpdateActiveCompositeSpec(*mState.activePreset->composite, {}, {},
                                                                             {}, &tags);
                           }
                       });
        }));

    col.push_back(VGap(10));
    col.push_back(rule());
    col.push_back(VGap(10));

    // ── Exposed Parameters ──
    auto epHeader = text(Tr("library.exposedParameters", {{"count", spec.exposedParams.size()}}), 12.5f, mTheme.Text(),
                         Weight::SemiBold);
    auto addEpBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    addEpBtn->Size(132, 24).Label(Tr("common.exposeParameter"), 11.0f);
    addEpBtn->onClick = [this] {
        if (!mState.activePreset || !mState.activePreset->composite)
        {
            return;
        }

        auto next = *mState.activePreset->composite;
        const auto& g = !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph
                                                             : mState.activePreset->graph;
        guitarfx::ExposedParameter ep;
        ep.paramId = "param" + std::to_string(next.exposedParams.size() + 1);
        ep.displayName = Tr("common.parameter");
        ep.curve = "linear";

        for (const auto& n : g.nodes)
        {
            if (n.type != guitarfx::kNodeTypeInput && n.type != guitarfx::kNodeTypeOutput)
            {
                ep.nodeId = n.id;

                if (const auto* info = mState.FindEffectType(n.type); info && !info->parameters.empty())
                {
                    const auto& p = info->parameters.front();
                    ep.nodeParamKey = p.key;
                    ep.displayName = p.name;
                    ep.minValue = p.minValue;
                    ep.maxValue = p.maxValue;
                    ep.defaultValue = p.defaultValue;
                    ep.unit = p.unit;
                }

                break;
            }
        }

        next.exposedParams.push_back(std::move(ep));
        mSession.Commands().UpdateActiveCompositeSpec(next);
    };
    col.push_back(FixedHeight(28, Row({Middle(epHeader), Stretch(), Middle(addEpBtn)})));
    col.push_back(VGap(6));

    for (std::size_t idx = 0; idx < spec.exposedParams.size(); ++idx)
    {
        const auto& ep = spec.exposedParams[idx];
        const auto* targetNode = graph.FindNode(ep.nodeId);
        const std::string nodeLabel =
            targetNode != nullptr
                ? guitarfx::uiclient::NodeDisplayName(mState, *targetNode)
                : (ep.nodeId.empty() ? Tr("library.selectNode") : (Tr("library.missing", {{"nodeId", ep.nodeId}})));
        const std::string paramLabel = ep.nodeParamKey.empty() ? Tr("library.selectParam") : ep.nodeParamKey;

        auto idBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        idBtn->Size(84, 24).Label(ep.paramId.empty() ? "id" : ep.paramId, 10.5f);
        idBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size())
            {
                return;
            }

            OpenPrompt(Tr("common.parameterId"), mState.activePreset->composite->exposedParams[idx].paramId,
                       Tr("common.set"), {}, [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedParams.size())
                           {
                               return;
                           }

                           auto next = *mState.activePreset->composite;
                           next.exposedParams[idx].paramId = val;
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto nameBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        nameBtn->Size(96, 24).Label(ep.displayName.empty() ? Tr("common.label") : ep.displayName, 10.5f);
        nameBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size())
            {
                return;
            }

            OpenPrompt(Tr("common.displayName"), mState.activePreset->composite->exposedParams[idx].displayName,
                       Tr("common.set"), {}, [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedParams.size())
                           {
                               return;
                           }

                           auto next = *mState.activePreset->composite;
                           next.exposedParams[idx].displayName = val;
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto nodeBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        nodeBtn->Size(116, 24).Label(nodeLabel, 10.5f);
        nodeBtn->onClick = [this, idx, b = nodeBtn.get()] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size())
            {
                return;
            }

            const auto& g = !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph
                                                                 : mState.activePreset->graph;
            std::vector<MenuItem> items;

            for (const auto& n : g.nodes)
            {
                if (n.type == guitarfx::kNodeTypeInput || n.type == guitarfx::kNodeTypeOutput)
                {
                    continue;
                }

                const std::string nid = n.id;
                const std::string ntype = n.type;
                items.push_back(
                    {guitarfx::uiclient::NodeDisplayName(mState, n) + " (" + nid + ")",
                     mState.activePreset->composite->exposedParams[idx].nodeId == nid, false, [this, idx, nid, ntype] {
                         if (!mState.activePreset || !mState.activePreset->composite ||
                             idx >= mState.activePreset->composite->exposedParams.size())
                         {
                             return;
                         }

                         auto next = *mState.activePreset->composite;
                         auto& row = next.exposedParams[idx];
                         row.nodeId = nid;

                         if (const auto* info = mState.FindEffectType(ntype); info && !info->parameters.empty())
                         {
                             const auto& p = info->parameters.front();
                             row.nodeParamKey = p.key;
                             row.displayName = p.name;
                             row.minValue = p.minValue;
                             row.maxValue = p.maxValue;
                             row.defaultValue = p.defaultValue;
                             row.unit = p.unit;
                         }

                         mSession.Commands().UpdateActiveCompositeSpec(next);
                     }});
            }

            if (!items.empty())
            {
                OpenDropdown(b->Bounds(), std::move(items), 200.0f);
            }
        };

        auto paramBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        paramBtn->Size(108, 24).Label(paramLabel, 10.5f);
        paramBtn->onClick = [this, idx, b = paramBtn.get()] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size())
            {
                return;
            }

            const auto& g = !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph
                                                                 : mState.activePreset->graph;
            const auto* tn = g.FindNode(mState.activePreset->composite->exposedParams[idx].nodeId);

            if (!tn)
            {
                return;
            }

            std::vector<MenuItem> items;

            if (const auto* info = mState.FindEffectType(tn->type))
            {
                for (const auto& p : info->parameters)
                {
                    items.push_back({p.name + " (" + p.key + ")",
                                     mState.activePreset->composite->exposedParams[idx].nodeParamKey == p.key, false,
                                     [this, idx, p] {
                                         if (!mState.activePreset || !mState.activePreset->composite ||
                                             idx >= mState.activePreset->composite->exposedParams.size())
                                         {
                                             return;
                                         }

                                         auto next = *mState.activePreset->composite;
                                         auto& row = next.exposedParams[idx];
                                         row.nodeParamKey = p.key;
                                         row.displayName = p.name;
                                         row.minValue = p.minValue;
                                         row.maxValue = p.maxValue;
                                         row.defaultValue = p.defaultValue;
                                         row.unit = p.unit;
                                         mSession.Commands().UpdateActiveCompositeSpec(next);
                                     }});
                }
            }

            if (!items.empty())
            {
                OpenDropdown(b->Bounds(), std::move(items), 200.0f);
            }
        };

        const std::string rangeStr = FormatCompactDouble(ep.minValue) + ".." + FormatCompactDouble(ep.maxValue) + " [" +
                                     FormatCompactDouble(ep.defaultValue) + "]" +
                                     (ep.unit.empty() ? "" : (" " + ep.unit));
        auto rangeBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        rangeBtn->Size(116, 24).Label(rangeStr, 10.0f);
        rangeBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size())
            {
                return;
            }

            const auto& r = mState.activePreset->composite->exposedParams[idx];
            const std::string initial = FormatCompactDouble(r.minValue) + ", " + FormatCompactDouble(r.maxValue) +
                                        ", " + FormatCompactDouble(r.defaultValue);
            OpenPrompt(Tr("library.rangeMinMaxDefault"), initial, Tr("common.set"), {.placeholder = "0, 1, 0.5"},
                       [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedParams.size())
                           {
                               return;
                           }

                           auto next = *mState.activePreset->composite;
                           auto parts = SplitTags(val);
                           auto& row = next.exposedParams[idx];
                           try
                           {
                               if (parts.size() >= 1)
                               {
                                   const double v = std::stod(parts[0]);

                                   if (std::isfinite(v))
                                   {
                                       row.minValue = v;
                                   }
                               }

                               if (parts.size() >= 2)
                               {
                                   const double v = std::stod(parts[1]);

                                   if (std::isfinite(v))
                                   {
                                       row.maxValue = v;
                                   }
                               }

                               if (parts.size() >= 3)
                               {
                                   const double v = std::stod(parts[2]);

                                   if (std::isfinite(v))
                                   {
                                       row.defaultValue = v;
                                   }
                               }
                           }
                           catch (...)
                           {
                           }
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto curveBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        curveBtn->Size(56, 24).Label(ep.curve.empty() ? "linear" : ep.curve, 10.5f);
        curveBtn->onClick = [this, idx, b = curveBtn.get()] {
            std::vector<MenuItem> items;

            for (const char* c : {"linear", "log", "exp"})
            {
                std::string cs = c;
                items.push_back({cs,
                                 mState.activePreset && mState.activePreset->composite &&
                                     idx < mState.activePreset->composite->exposedParams.size() &&
                                     mState.activePreset->composite->exposedParams[idx].curve == cs,
                                 false, [this, idx, cs] {
                                     if (!mState.activePreset || !mState.activePreset->composite ||
                                         idx >= mState.activePreset->composite->exposedParams.size())
                                     {
                                         return;
                                     }

                                     auto next = *mState.activePreset->composite;
                                     next.exposedParams[idx].curve = cs;
                                     mSession.Commands().UpdateActiveCompositeSpec(next);
                                 }});
            }

            OpenDropdown(b->Bounds(), std::move(items), 100.0f);
        };

        auto upBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        upBtn->Size(24, 24).Label("\xE2\x86\x91", 11.0f).Disabled(idx == 0);
        upBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite || idx == 0 ||
                idx >= mState.activePreset->composite->exposedParams.size())
            {
                return;
            }

            auto next = *mState.activePreset->composite;
            std::swap(next.exposedParams[idx - 1], next.exposedParams[idx]);
            mSession.Commands().UpdateActiveCompositeSpec(next);
        };

        auto downBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        downBtn->Size(24, 24).Label("\xE2\x86\x93", 11.0f).Disabled(idx + 1 >= spec.exposedParams.size());
        downBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx + 1 >= mState.activePreset->composite->exposedParams.size())
            {
                return;
            }

            auto next = *mState.activePreset->composite;
            std::swap(next.exposedParams[idx], next.exposedParams[idx + 1]);
            mSession.Commands().UpdateActiveCompositeSpec(next);
        };

        auto rmBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        rmBtn->Size(24, 24).Label("\xC3\x97", 12.0f);
        rmBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedParams.size())
            {
                return;
            }

            auto next = *mState.activePreset->composite;
            next.exposedParams.erase(next.exposedParams.begin() + static_cast<std::ptrdiff_t>(idx));
            mSession.Commands().UpdateActiveCompositeSpec(next);
        };

        col.push_back(
            FixedHeight(28, Row({Middle(idBtn), HGap(4), Middle(nameBtn), HGap(4), Middle(nodeBtn), HGap(4),
                                 Middle(paramBtn), HGap(4), Middle(rangeBtn), HGap(4), Middle(curveBtn), Stretch(),
                                 Middle(upBtn), HGap(2), Middle(downBtn), HGap(4), Middle(rmBtn)})));
        col.push_back(VGap(4));
    }

    col.push_back(VGap(8));
    col.push_back(rule());
    col.push_back(VGap(8));

    // ── Exposed Resources ──
    auto erHeader = text(Tr("library.exposedResources", {{"count", spec.exposedResources.size()}}), 12.5f,
                         mTheme.Text(), Weight::SemiBold);
    auto addErBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    addErBtn->Size(132, 24).Label(Tr("common.exposeResource"), 11.0f);
    addErBtn->onClick = [this] {
        if (!mState.activePreset || !mState.activePreset->composite)
        {
            return;
        }

        auto next = *mState.activePreset->composite;
        const auto& g = !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph
                                                             : mState.activePreset->graph;
        guitarfx::ExposedResource er;
        er.resourceId = "resource" + std::to_string(next.exposedResources.size() + 1);
        er.displayName = Tr("common.resource");
        er.resourceType = "nam";
        er.resourceIndex = 0;
        er.allowBrowseFile = true;

        for (const auto& n : g.nodes)
        {
            if (n.type == guitarfx::kNodeTypeInput || n.type == guitarfx::kNodeTypeOutput)
            {
                continue;
            }

            const auto* info = mState.FindEffectType(n.type);
            const std::string rt = info && !info->resourceType.empty()
                                       ? info->resourceType
                                       : (!n.resources.empty() ? n.resources.front().resourceType : std::string());

            if (!rt.empty() && rt != "plugin")
            {
                er.nodeId = n.id;
                er.resourceType = rt;
                er.displayName =
                    rt == "nam" ? Tr("common.ampModel") : (rt == "ir" ? Tr("common.cabinetIr") : Tr("common.resource"));
                break;
            }
        }

        next.exposedResources.push_back(std::move(er));
        mSession.Commands().UpdateActiveCompositeSpec(next);
    };
    col.push_back(FixedHeight(28, Row({Middle(erHeader), Stretch(), Middle(addErBtn)})));
    col.push_back(VGap(6));

    for (std::size_t idx = 0; idx < spec.exposedResources.size(); ++idx)
    {
        const auto& er = spec.exposedResources[idx];
        const auto* targetNode = graph.FindNode(er.nodeId);
        const std::string nodeLabel =
            targetNode != nullptr
                ? guitarfx::uiclient::NodeDisplayName(mState, *targetNode)
                : (er.nodeId.empty() ? Tr("library.selectNode") : (Tr("library.missing", {{"nodeId", er.nodeId}})));

        auto idBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        idBtn->Size(92, 24).Label(er.resourceId.empty() ? "id" : er.resourceId, 10.5f);
        idBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size())
            {
                return;
            }

            OpenPrompt(Tr("common.resourceId"), mState.activePreset->composite->exposedResources[idx].resourceId,
                       Tr("common.set"), {}, [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedResources.size())
                           {
                               return;
                           }

                           auto next = *mState.activePreset->composite;
                           next.exposedResources[idx].resourceId = val;
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto nameBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        nameBtn->Size(108, 24).Label(er.displayName.empty() ? Tr("common.label") : er.displayName, 10.5f);
        nameBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size())
            {
                return;
            }

            OpenPrompt(Tr("common.displayName"), mState.activePreset->composite->exposedResources[idx].displayName,
                       Tr("common.set"), {}, [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedResources.size())
                           {
                               return;
                           }

                           auto next = *mState.activePreset->composite;
                           next.exposedResources[idx].displayName = val;
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto nodeBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        nodeBtn->Size(130, 24).Label(nodeLabel, 10.5f);
        nodeBtn->onClick = [this, idx, b = nodeBtn.get()] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size())
            {
                return;
            }

            const auto& g = !mState.activePreset->scenes.empty() ? mState.activePreset->scenes.front().graph
                                                                 : mState.activePreset->graph;
            std::vector<MenuItem> items;

            for (const auto& n : g.nodes)
            {
                if (n.type == guitarfx::kNodeTypeInput || n.type == guitarfx::kNodeTypeOutput)
                {
                    continue;
                }

                const auto* info = mState.FindEffectType(n.type);
                const std::string rt = info && !info->resourceType.empty()
                                           ? info->resourceType
                                           : (!n.resources.empty() ? n.resources.front().resourceType : std::string());

                if (rt.empty() || rt == "plugin")
                {
                    continue;
                }

                const std::string nid = n.id;
                items.push_back({guitarfx::uiclient::NodeDisplayName(mState, n) + " (" + rt + ")",
                                 mState.activePreset->composite->exposedResources[idx].nodeId == nid, false,
                                 [this, idx, nid, rt] {
                                     if (!mState.activePreset || !mState.activePreset->composite ||
                                         idx >= mState.activePreset->composite->exposedResources.size())
                                     {
                                         return;
                                     }

                                     auto next = *mState.activePreset->composite;
                                     next.exposedResources[idx].nodeId = nid;
                                     next.exposedResources[idx].resourceType = rt;
                                     mSession.Commands().UpdateActiveCompositeSpec(next);
                                 }});
            }

            if (!items.empty())
            {
                OpenDropdown(b->Bounds(), std::move(items), 200.0f);
            }
        };

        auto slotBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        slotBtn->Size(64, 24).Label(Tr("library.slot", {{"resourceIndex", er.resourceIndex}}), 10.5f);
        slotBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size())
            {
                return;
            }

            OpenPrompt(Tr("composites.innerSlotIndex"),
                       std::to_string(mState.activePreset->composite->exposedResources[idx].resourceIndex),
                       Tr("common.set"), {}, [this, idx](const std::string& val) {
                           if (!mState.activePreset || !mState.activePreset->composite ||
                               idx >= mState.activePreset->composite->exposedResources.size())
                           {
                               return;
                           }

                           auto next = *mState.activePreset->composite;
                           try
                           {
                               next.exposedResources[idx].resourceIndex = std::max(0, std::stoi(val));
                           }
                           catch (...)
                           {
                           }
                           mSession.Commands().UpdateActiveCompositeSpec(next);
                       });
        };

        auto browseBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        browseBtn->Size(64, 24).Label(Tr("common.browse"), 10.5f).Lit(er.allowBrowseFile);
        browseBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size())
            {
                return;
            }

            auto next = *mState.activePreset->composite;
            next.exposedResources[idx].allowBrowseFile = !next.exposedResources[idx].allowBrowseFile;
            mSession.Commands().UpdateActiveCompositeSpec(next);
        };

        auto rmBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        rmBtn->Size(24, 24).Label("\xC3\x97", 12.0f);
        rmBtn->onClick = [this, idx] {
            if (!mState.activePreset || !mState.activePreset->composite ||
                idx >= mState.activePreset->composite->exposedResources.size())
            {
                return;
            }

            auto next = *mState.activePreset->composite;
            next.exposedResources.erase(next.exposedResources.begin() + static_cast<std::ptrdiff_t>(idx));
            mSession.Commands().UpdateActiveCompositeSpec(next);
        };

        col.push_back(FixedHeight(28, Row({Middle(idBtn), HGap(4), Middle(nameBtn), HGap(4), Middle(nodeBtn), HGap(4),
                                           Middle(slotBtn), HGap(4), Middle(browseBtn), Stretch(), Middle(rmBtn)})));
        col.push_back(VGap(4));
    }

    return Col(std::move(col));
}
} // namespace nanoq::ui
