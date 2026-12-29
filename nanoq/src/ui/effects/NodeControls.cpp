// The effect page's controls that are not parameters: a node's model and IR slots, the list a
// long enum chooses from, a split's branch count, and renaming a node.
//
// A slot is the web UI's resource picker (signalPath/paramsPanel/resourceSelector.ts): what is
// loaded, previous and next through the library, the whole library by category, a file from
// disk (the engine shows the dialog and adds the file to the library), and clearing an optional
// slot such as the IR Cabinet's IR B.

#include "config/AppConfig.generated.h"
#include "ui/shell/Shell.h"
#include "ui/widgets/Spinner.h"

#include "ui/UiText.h"
#include "uiclient/BlendMix.h"
#include "uiclient/ChainLayout.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/ParamFormat.h"
#include "uiclient/ResourceIndex.h"
#include "uiclient/SplitRouting.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <map>
#include <set>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
/// The library's entries of one type in the order the chooser lists them, which previous/next
/// steps through (uiclient::ResourceIndex, as the web UI's library navigation): each file once,
/// favourites first, by name, packs together; within the category of what the slot plays, as
/// the web UI steps within the slot's category.
std::vector<const LibraryResource*> OrderedResources(const ClientState& state, const std::string& resourceType,
                                                     const std::string& currentId = {})
{
    ResourceFilter filter;

    if (const auto* current = currentId.empty() ? nullptr : state.FindLibraryResource(resourceType, currentId))
    {
        const auto first = current->category.find_first_not_of(" 	");

        if (first != std::string::npos)
        {
            filter.category = current->category.substr(first, current->category.find_last_not_of(" 	") - first + 1);
        }
    }

    auto list = NavigationOrder(state, FilterLibrary(state, resourceType, filter, currentId));

    if (list.empty() && filter.category != "all")
    {
        list = NavigationOrder(state, FilterLibrary(state, resourceType, ResourceFilter{}, currentId));
    }

    return list;
}

/// The slot's resource reference, or null when it is empty.
const guitarfx::ResourceRef* SlotRef(const guitarfx::GraphNode& node, int resourceIndex)
{
    const auto index = static_cast<std::size_t>(std::max(0, resourceIndex));

    if (index >= node.resources.size())
    {
        return nullptr;
    }

    const auto& ref = node.resources[index];
    return ref.IsLibraryRef() || ref.IsFilePath() ? &ref : nullptr;
}

/// Where the slot's resource sits in `list`, or -1.
int IndexIn(const std::vector<const LibraryResource*>& list, const guitarfx::ResourceRef* ref)
{
    if (ref == nullptr)
    {
        return -1;
    }

    for (std::size_t i = 0; i < list.size(); ++i)
    {
        if ((!ref->resourceId.empty() && list[i]->id == ref->resourceId) ||
            (ref->IsFilePath() && list[i]->filePath == guitarfx::util::PathToUtf8(ref->filePath)))
        {
            return static_cast<int>(i);
        }
    }

    return -1;
}

/// The theme's --radius-sm and --radius-md: 4 and 6, 2 and 3 in the square-cut Stage and Eleven.
bool SquareCut(const Theme& theme)
{
    return theme.Name() == "stage" || theme.Name() == "high-gain";
}

float RadiusSm(const Theme& theme)
{
    return SquareCut(theme) ? 2.0f : 4.0f;
}

float RadiusMd(const Theme& theme)
{
    return SquareCut(theme) ? 3.0f : 6.0f;
}

/// The IR list's buttons (irSlotList.ts): its list button and close cross, the two source tabs
/// and a row's A and B. Each an input-coloured box with a medium border in secondary ink, the
/// border lit with the accent and the ink brightened under the pointer; the chosen source tab in
/// the accent.
class IrListButton final : public Pressable
{
  public:
    enum class Kind
    {
        Toggle, // .ir-slot-list-toggle: the list's icon, 30 by 29
        Close,  // .ir-slot-list-toggle.is-close: a cross, 26 by 26
        Source, // .ir-slot-list-source: "IR A · Library", sharing the header's width
        Assign  // .ir-slot-list-assign: A or B, 22 by 20
    };

    IrListButton(const Theme& theme, Icons& icons, Kind kind, std::string label = {}, bool active = false)
        : mTheme(theme), mIcons(icons), mKind(kind), mLabel(std::move(label)), mActive(active)
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = mKind == Kind::Source ? AccessRole::Tab : AccessRole::Button;
        info.name = NameOr(mKind == Kind::Toggle  ? Tr("effects.showIrList")
                           : mKind == Kind::Close ? Tr("effects.hideIrList")
                                                  : mLabel);
        info.selected = mActive;
        return info;
    }

    /// Its name, where nothing else was given: only its icon is printed.
    [[nodiscard]] std::string TooltipText() const override
    {
        return mTooltip.empty() && mKind != Kind::Source && mKind != Kind::Assign ? Describe().name : mTooltip;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        switch (mKind)
        {
        case Kind::Toggle:
            return {{30.0f, 29.0f}, {30.0f, 29.0f}};
        case Kind::Close:
            return {{26.0f, 26.0f}, {26.0f, 26.0f}};
        case Kind::Source:
            return {{24.0f, 22.0f}, {el::full_extent, 22.0f}};
        case Kind::Assign:
            break;
        }

        return {{22.0f, 20.0f}, {22.0f, 20.0f}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const float radius = mKind == Kind::Toggle ? RadiusMd(mTheme) : RadiusSm(mTheme);
        const bool lit = mActive || mHover;
        cnv.fill_style(mTheme.Input());
        cnv.fill_round_rect(b, radius);
        cnv.stroke_style(lit ? mTheme.Accent() : mTheme.BorderStrong());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), radius);
        const auto ink = mActive ? mTheme.Accent() : mHover ? mTheme.Text() : mTheme.TextSecondary();

        if (mKind == Kind::Toggle || mKind == Kind::Close)
        {
            const auto c = cycfi::artist::center_point(b);
            mIcons.Draw(cnv, mKind == Kind::Toggle ? "ui-list" : "ui-close",
                        el::rect{c.x - 7.5f, c.y - 7.5f, c.x + 7.5f, c.y + 7.5f}, ink);
            return;
        }

        FillText(cnv, mLabel, Font(Weight::SemiBold).size(10.0f), ink, b.inset(6.0f, 0.0f), HAlign::Centre);
    }

  private:
    const Theme& mTheme;
    Icons& mIcons;
    Kind mKind;
    std::string mLabel;
    bool mActive;
};

/// "A" or "B" on a row whose IR that slot plays (.ir-slot-list-row-loaded): a pill in the accent.
class LoadedBadge final : public el::element
{
  public:
    LoadedBadge(const Theme& theme, std::string letter) : mTheme(theme), mLetter(std::move(letter))
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{16.0f, 16.0f}, {16.0f, 16.0f}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        cnv.fill_style(mTheme.Accent());
        cnv.fill_round_rect(ctx.bounds, ctx.bounds.height() * 0.5f);
        FillText(cnv, mLetter, Font(Weight::SemiBold).size(10.0f), mTheme.Input(), ctx.bounds, HAlign::Centre);
    }

  private:
    const Theme& mTheme;
    std::string mLetter;
};

/// The IR list's state per cabinet across the page's rebuilds, as the web UI keeps it: whose
/// list it shows (IR A's or IR B's) and the filter. UI thread.
struct IrListState
{
    int sourceSlot = 0;
    std::string query;
    // Where the list was scrolled to: A/B on a lower row, or a slot's prev/next, rebuilds it.
    std::weak_ptr<el::port_base> scroll;
};

std::map<std::string, IrListState>& IrListStates()
{
    static std::map<std::string, IrListState> states;
    return states;
}

/// The plugin host's load-error box: a title and a line.
constexpr float kPluginErrorHeight = 46.0f;

/// Rows drawn at once; a filter narrows a longer list (irSlotList.ts MAX_ROWS).
constexpr std::size_t kIrListMaxRows = 300;
} // namespace

Ptr Shell::BuildResourceSlot(const guitarfx::GraphNode& node, const std::string& resourceType, int resourceIndex,
                             const std::string& label, bool optional, bool stacked, bool allowBrowse, float* bareWidth)
{
    auto& commands = mSession.Commands();
    const std::string nodeId = node.id;
    const auto* ref = SlotRef(node, resourceIndex);
    const auto list = OrderedResources(mState, resourceType, ref != nullptr ? ref->resourceId : std::string());
    const int at = IndexIn(list, ref);
    const bool missing =
        ref != nullptr && std::find(mState.missingNodeResources.begin(), mState.missingNodeResources.end(), nodeId) !=
                              mState.missingNodeResources.end();

    std::string name = ref != nullptr
                           ? NodeResourceName(mState, node, static_cast<std::size_t>(std::max(0, resourceIndex)))
                           : std::string();

    if (name.empty())
    {
        name = optional ? Tr("common.none") : Tr("common.choose2");
    }

    // The row the web UI draws (.resource-slot-row): the slot's name in small capitals, previous,
    // the loaded resource (a tap opens the library, where Browse is too), next, and clear.
    auto heading = std::make_shared<Text>(mTheme, Upper(label), 10.0f, Weight::SemiBold);
    heading->AccessHeading(2); // a section title, to a screen reader
    heading->Colour(mTheme.DarkOr(el::rgba(220, 227, 243, 173), mTheme.TextSecondary())).Fixed(true);

    // Previous and next wrap round the library; with nothing loaded they start at either end.
    auto step = [this, nodeId, resourceType, resourceIndex](int delta) {
        return [this, nodeId, resourceType, resourceIndex, delta] {
            const auto* n = SelectedNode();

            if (n == nullptr || n->id != nodeId)
            {
                return;
            }

            const auto* current = SlotRef(*n, resourceIndex);
            const auto ordered =
                OrderedResources(mState, resourceType, current != nullptr ? current->resourceId : std::string());

            if (ordered.empty())
            {
                return;
            }

            const int count = static_cast<int>(ordered.size());
            const int now = IndexIn(ordered, SlotRef(*n, resourceIndex));
            const int next = now < 0 ? (delta > 0 ? 0 : count - 1) : ((now + delta) % count + count) % count;
            mSession.Commands().SetNodeResource(nodeId, resourceType, ordered[static_cast<std::size_t>(next)]->id,
                                                resourceIndex);
        };
    };

    const bool library = resourceType == "nam" || resourceType == "ir";
    const std::string what = resourceType == "nam" ? "model" : resourceType == "ir" ? "impulse response" : "file";
    auto slate = [this](const char* icon, std::function<void()> onClick, bool enabled) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, icon, IconButton::Look::Slate);
        b->Size(26, 26).IconSize(13).Disabled(!enabled);
        b->onClick = std::move(onClick);
        return b;
    };

    auto choose =
        std::make_shared<SelectField>(mTheme, mIcons, missing ? Tr("effects.fileMissing", {{"name", name}}) : name,
                                      at >= 0 || ref != nullptr, missing);
    choose->AccessName(what == "model"      ? Tr("common.model")
                       : what == "resource" ? label
                                            : Tr("effects.impulseResponse"));
    choose->onClick = [this, nodeId, resourceType, resourceIndex] {
        OpenResourceBrowser(nodeId, resourceType, resourceIndex);
    };

    // A Custom Effect's or composite's own kind of file (a module, a data blob) has no browser:
    // the library's files of that kind and Browse, as the web UI's drop-down and folder button
    // (resourceSelector.ts).
    if (!library)
    {
        choose->onClick = [this, nodeId, resourceType, resourceIndex, label, allowBrowse] {
            const auto* n = SelectedNode();

            if (n == nullptr || n->id != nodeId)
            {
                return;
            }

            const auto* current = SlotRef(*n, resourceIndex);
            std::vector<MenuItem> items;
            items.push_back({Tr("common.none"), current == nullptr || current->resourceId.empty(), false,
                             [this, nodeId, resourceType, resourceIndex] {
                                 mSession.Commands().SetNodeResource(nodeId, resourceType, {}, resourceIndex);
                             }});

            for (const auto* entry : OrderedResources(mState, resourceType))
            {
                items.push_back({entry->name.empty() ? entry->id : entry->name,
                                 current != nullptr && current->resourceId == entry->id, false,
                                 [this, nodeId, resourceType, resourceIndex, id = entry->id] {
                                     mSession.Commands().SetNodeResource(nodeId, resourceType, id, resourceIndex);
                                 }});
            }

            if (allowBrowse)
            {
                MenuItem browse{Tr("common.browseForFile"), false, false, [this, nodeId, resourceType, resourceIndex] {
                                    mSession.Commands().BrowseNodeResource(nodeId, resourceType, resourceIndex);
                                }};
                browse.icon = "ui-folder";
                items.push_back(std::move(browse));
            }

            OpenMenu(label.empty() ? std::string(Tr("common.resource")) : label, std::move(items));
        };
    }

    auto clear = slate(
        "ui-close",
        [&commands, nodeId, resourceType, resourceIndex] {
            commands.SetNodeResource(nodeId, resourceType, {}, resourceIndex);
        },
        ref != nullptr);
    clear->AccessName(Tr("common.clear2", {{"label", what}}));
    // A model or IR walks the list it was last picked from (the browser keeps it); stepping a
    // Tone3000 set stops at its ends.
    const auto stepper = [this, nodeId, resourceType, resourceIndex, step,
                          library](int delta) -> std::function<void()> {
        if (!library)
        {
            return step(delta);
        }

        return [this, nodeId, resourceType, resourceIndex, delta] {
            StepSlotResource(nodeId, resourceType, resourceIndex, delta);
        };
    };
    const auto canStep = [this, nodeId, resourceType, resourceIndex, library, &list](int delta) {
        return library ? CanStepSlotResource(nodeId, resourceType, resourceIndex, delta) : !list.empty();
    };
    auto previous = slate("ui-prev", stepper(-1), canStep(-1));
    previous->AccessName(Tr("effects.previous", {{"what", what}}));
    auto next = slate("ui-next", stepper(1), canStep(1));
    next->AccessName(Tr("effects.next", {{"what", what}}));

    // Nothing loaded: the field is the slot's call to action (resourcePickerLabel.ts), and a
    // clear that has nothing to clear goes.
    const bool empty = ref == nullptr || (ref->resourceId.empty() && !ref->IsFilePath() && ref->embeddedId.empty());
    Ptr field = choose;

    if (empty && !missing)
    {
        const std::string prompt =
            resourceType == "ir"     ? (optional ? Tr("library.addASecondIr") : Tr("library.chooseAnIr"))
            : resourceType == "nam"  ? Tr("library.chooseAModel")
            : resourceType == "wasm" ? Tr("effects.chooseAModule")
                                     : Tr("common.choose", {{"label", Lower(label.empty() ? "a file" : label)}});
        const std::string hint = resourceType == "ir"    ? "or drop a .wav file here"
                                 : resourceType == "nam" ? "or drop a .nam file here"
                                                         : "";
        auto zone = std::make_shared<EmptySlotField>(mTheme, prompt, hint, optional);
        zone->onClick = choose->onClick;
        field = zone;
    }

    auto controls = empty && !missing ? Row({previous, HGap(6), field, HGap(6), next})
                                      : Row({previous, HGap(6), field, HGap(6), next, HGap(6), clear});

    if (bareWidth != nullptr)
    {
        const std::string shown = missing ? std::string(Tr("effects.fileMissing", {{"name", name}})) : name;
        *bareWidth = empty && !missing ? 360.0f
                                       : std::ceil(MeasureTextWidth(shown, Font(Weight::Medium).size(12.0f))) + 34.0f +
                                             3.0f * (26.0f + 6.0f);
        return controls;
    }

    // On a card that names the slot itself (the IR Cabinet's A and B), the row alone.
    if (stacked && label.empty())
    {
        return controls;
    }

    // Stacked, as the effect editor's model card (.neural-model-resource-selector): the label
    // over the row, which takes the card's width.
    if (stacked)
    {
        heading->Colour(mTheme.DarkOr(el::rgba(220, 227, 243, 200), mTheme.TextSecondary()));

        // Touch sizes: the row's buttons and field are hit over 36 px (EffectPage.cpp StackedSlot).
        // The field names the model or IR; never its path, which for a tone being previewed is a
        // temporary folder's.
        return Col({FixedHeight(16, heading), VGap(6), FixedHeight(metrics::Touch() ? 36 : 26, controls)});
    }

    return Row({FixedWidth(std::max(46.0f, MeasureTextWidth(Upper(label), Font(Weight::SemiBold).size(10.0f)) + 4.0f),
                           heading),
                HGap(10), controls});
}

Ptr Shell::BuildSplitBranches(const guitarfx::GraphNode& splitter)
{
    // The count is the splitter's outgoing edges; a branch holding effects cannot be removed,
    // so a count below those is offered disabled (splitBranches.ts).
    int count = 0;
    int holding = 0;

    if (mState.activePreset)
    {
        for (const auto& edge : mState.activePreset->graph.edges)
        {
            if (edge.from == splitter.id)
            {
                ++count;
            }
        }

        const auto layout = BuildChainLayout(mState.activePreset->graph);

        // At any depth: a split nested in a branch has its Branches control too.
        if (const auto* item = layout.FindParallel(splitter.id); item != nullptr && item->splitNodeId == splitter.id)
        {
            holding = static_cast<int>(std::count_if(item->branches.begin(), item->branches.end(),
                                                     [](const ChainBranch& b) { return !b.nodeIds.empty(); }));
        }
    }

    auto heading = std::make_shared<Text>(mTheme, TrUpper("effects.branches2"), 11.0f, Weight::SemiBold);
    heading->Colour(mTheme.TextSecondary());

    std::vector<Ptr> row;

    for (int n = 2; n <= 4; ++n)
    {
        auto b = std::make_shared<Button>(
            mTheme, std::to_string(n),
            [this, id = splitter.id, n, count] {
                if (n != count)
                {
                    mSession.Commands().SetSplitBranchCount(id, n);
                }
            },
            Button::Style::Plain);
        b->MinWidth(52).Selected(n == count).Enabled(n >= holding);

        if (!row.empty())
        {
            row.push_back(HGap(6));
        }

        row.push_back(b);
    }

    std::vector<Ptr> actions{Row(row), HGap(16)};

    if (holding <= 1)
    {
        auto collapse = std::make_shared<Button>(
            mTheme, Tr("effects.backToOneLane"), [this, id = splitter.id] { mSession.Commands().CollapseSplit(id); },
            Button::Style::Plain);
        collapse->TextSize(metrics::kSmallText);
        actions.push_back(collapse);
    }

    actions.push_back(Stretch());

    // What the branches get, when the splitter routes them, then how branches come and go
    // (splitBranches.ts).
    std::vector<Ptr> column{FixedHeight(20, heading), VGap(4), FixedHeight(metrics::kRowHeight, Row(actions)), VGap(8)};
    const auto hintLine = [&](const std::string& text) {
        auto hint = std::make_shared<Text>(mTheme, text, metrics::kSmallText);
        hint->Colour(mTheme.TextMuted());
        column.push_back(FixedHeight(18, hint));
    };

    if (const auto routing = guitarfx::uiclient::DescribeSplitRouting(splitter, count); !routing.empty())
    {
        hintLine(routing);
    }

    hintLine(Tr("effects.newBranchesStartEmptyOnly"));
    return Col(std::move(column));
}

void Shell::RenameNodeWithPrompt(const std::string& nodeId)
{
    const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;

    if (node == nullptr || IsBoundaryNode(*node))
    {
        return;
    }

    OpenPrompt(Tr("effects.renameEffect"), NodeDisplayName(mState, *node), Tr("common.rename"),
               [this, nodeId](const std::string& entered) { mSession.Commands().RenameNode(nodeId, entered); });
}

std::string Shell::PluginLoadFailureText(const guitarfx::GraphNode& node) const
{
    const auto failed = mState.pluginLoadFailures.find(node.id);

    if (failed == mState.pluginLoadFailures.end())
    {
        return {};
    }

    // Only while the plugin that failed is still the one picked (getHostedPluginLoadFailureForResource).
    const auto& f = failed->second;
    const auto* ref = SlotRef(node, 0);
    const bool current = ref == nullptr || (f.resourceId.empty() && f.filePath.empty()) ||
                         (!f.resourceId.empty() && f.resourceId == ref->resourceId) ||
                         (!f.filePath.empty() && f.filePath == guitarfx::util::PathToUtf8(ref->filePath));

    if (!current)
    {
        return {};
    }

    const auto message = f.message.empty() ? std::string(Tr("effects.theSelectedPluginCannotBe")) : f.message;
    return f.errorCode.empty() ? message : Tr("effects.code", {{"baseDetail", message}, {"errorCode", f.errorCode}});
}

float Shell::PluginHostHeight(const guitarfx::GraphNode& node) const
{
    return 28.0f + 8.0f + 26.0f + 6.0f + 210.0f +
           (PluginLoadFailureText(node).empty() ? 0.0f : kPluginErrorHeight + 8.0f);
}

Ptr Shell::BuildPluginHost(const guitarfx::GraphNode& node)
{
    // The web UI's plugin host (signalPath/hostedPlugins.ts): the scanned plugins, favourites
    // first then by name, a click loads one; double-click loads and opens the plugin UI;
    // the heart keeps it at the top (plugins.hostFavorites, shared); Open Plugin shows the
    // plugin's own window; Browse... loads one from a file.
    constexpr const char* kFavouritesSetting = guitarfx::settings::kPluginsHostFavorites;
    const std::string nodeId = node.id;
    const auto* ref = SlotRef(node, 0);
    const bool loading = mState.pluginLoadsPending.count(nodeId) > 0;
    const std::string loadFailure = PluginLoadFailureText(node);

    if (mPluginHostScrollNodeId != nodeId)
    {
        mPluginHostScroll.reset();
        mPluginHostScrollNodeId = nodeId;
    }

    if (mPluginHostOpenEditorAfterLoadNode == nodeId && !loading)
    {
        mPluginHostOpenEditorAfterLoadNode.clear();

        if (ref != nullptr && loadFailure.empty())
        {
            mSession.Commands().SetNodeConfig(nodeId, "showPluginEditor", "1");
        }
    }

    std::set<std::string> favourites;

    if (const auto it = mState.appSettings.find(kFavouritesSetting); it != mState.appSettings.end() && it->is_array())
    {
        for (const auto& v : *it)
        {
            if (v.is_string())
            {
                favourites.insert(v.get<std::string>());
            }
        }
    }

    std::vector<const LibraryResource*> plugins;

    if (const auto it = mState.resources.find("plugin"); it != mState.resources.end())
    {
        for (const auto& r : it->second)
        {
            plugins.push_back(&r);
        }
    }

    std::stable_sort(plugins.begin(), plugins.end(), [](const LibraryResource* a, const LibraryResource* b) {
        return Lower(a->name) < Lower(b->name);
    });

    // What is loaded, and the two actions.
    std::string current = Tr("effects.noPluginLoaded");

    if (ref != nullptr)
    {
        current = guitarfx::util::PathToUtf8(ref->filePath.filename());

        for (const auto* p : plugins)
        {
            if (p->id == ref->resourceId)
            {
                current = p->name;
            }
        }
    }

    Ptr name;

    if (loading)
    {
        // .plugin-host-loading: a 12 px ring, faint with a primary-coloured top, 0.8 s a turn, and
        // "Loading plugin…" at 11 px, 6 px apart.
        SpinnerLook look;
        look.diameter = 12.0f;
        look.stroke = 2.0f;
        look.head = mTheme.Accent();
        look.track = el::rgba(120, 138, 172, 89);
        look.headDegrees = 90.0f;
        look.period = 0.8;
        auto spinner = std::make_shared<Spinner>(look);
        mLive.Feed(spinner, [](Spinner& s) { return s.Tick(); });
        auto label = std::make_shared<Text>(mTheme, Tr("effects.loadingPlugin"), 11.0f);
        label->Colour(mTheme.IsLight() ? el::rgba(69, 83, 110, 184) : el::rgba(168, 180, 208, 255));
        name = Row({Middle(spinner), HGap(6), Middle(label)});
    }
    else
    {
        auto text = std::make_shared<Text>(mTheme, current, 12.0f, Weight::SemiBold);
        text->Colour(mTheme.Ink());
        name = text;
    }

    auto open = std::make_shared<Button>(mTheme, Tr("common.openPlugin"), [this, nodeId] {
        mSession.Commands().SetNodeConfig(nodeId, "showPluginEditor", "1");
    });
    open->Enabled(ref != nullptr && !loading);
    auto browse = std::make_shared<Button>(
        mTheme, Tr("common.browse2"), [this, nodeId] { mSession.Commands().BrowseNodeResource(nodeId, "plugin", 0); });
    auto top = Row({name, HGap(8), open, HGap(6), browse});

    const auto formatOf = [](const std::string& path) {
        std::string format = guitarfx::util::PathToUtf8(std::filesystem::u8path(path).extension());

        if (!format.empty() && format.front() == '.')
        {
            format.erase(0, 1);
        }

        return Upper(format);
    };

    std::size_t favouriteCount = 0;

    for (const auto* p : plugins)
    {
        if (favourites.count(p->id) > 0)
        {
            ++favouriteCount;
        }
    }

    auto allFilter = std::make_shared<Button>(
        mTheme, Tr("effects.allPlugins"),
        [this] {
            if (mPluginHostFavouritesOnly)
            {
                mPluginHostFavouritesOnly = false;
                mPluginHostScroll.reset();
                Mark(kPage);
            }
        },
        !mPluginHostFavouritesOnly ? Button::Style::Primary : Button::Style::Plain);
    const std::string favLabel = favouriteCount > 0 ? (Tr("common.favourites2", {{"count", favouriteCount}}))
                                                    : std::string(Tr("common.favourites"));
    auto favFilter = std::make_shared<Button>(
        mTheme, favLabel,
        [this] {
            if (!mPluginHostFavouritesOnly)
            {
                mPluginHostFavouritesOnly = true;
                mPluginHostScroll.reset();
                Mark(kPage);
            }
        },
        mPluginHostFavouritesOnly ? Button::Style::Primary : Button::Style::Plain);
    auto filterBar = Row({allFilter, HGap(6), favFilter, Stretch()});

    constexpr float kRowHeight = 44.0f;
    std::vector<Ptr> rows;
    int selectedRowIndex = -1;

    // A plugin loaded from a file rather than the library leads the list, picked
    // (.plugin-host-item.is-custom).
    if (!mPluginHostFavouritesOnly && ref != nullptr && ref->resourceId.empty() && !ref->filePath.empty())
    {
        const auto path = guitarfx::util::PathToUtf8(ref->filePath);
        auto custom = std::make_shared<ListRow>(mTheme, guitarfx::util::PathToUtf8(ref->filePath.filename()),
                                                formatOf(path), true, false, [] {});

        if (!path.empty())
        {
            custom->Note(path);
        }

        custom->onDoubleClick = [this, nodeId, loading] {
            if (!loading)
            {
                mSession.Commands().SetNodeConfig(nodeId, "showPluginEditor", "1");
            }
        };
        selectedRowIndex = 0;
        rows.push_back(FixedHeight(kRowHeight, std::move(custom)));
    }

    for (const auto* p : plugins)
    {
        const bool fav = favourites.count(p->id) > 0;

        if (mPluginHostFavouritesOnly && !fav)
        {
            continue;
        }

        const bool selected = ref != nullptr && ref->resourceId == p->id && ref->filePath.empty();

        if (selected)
        {
            selectedRowIndex = static_cast<int>(rows.size());
        }

        auto row = std::make_shared<ListRow>(mTheme, p->name, formatOf(p->filePath), selected, false,
                                             [this, nodeId, id = p->id, selected, loading] {
                                                 if (loading || selected)
                                                 {
                                                     return;
                                                 }

                                                 mPluginHostOpenEditorAfterLoadNode.clear();
                                                 mSession.Commands().SetNodeResource(nodeId, "plugin", id, 0);
                                                 NoteChainEdit();
                                                 Mark(kPage);
                                             });

        if (!p->filePath.empty())
        {
            row->Note(p->filePath);
        }

        row->onDoubleClick = [this, nodeId, id = p->id, selected, loading] {
            if (loading)
            {
                mPluginHostOpenEditorAfterLoadNode = nodeId;
                return;
            }

            if (selected)
            {
                mSession.Commands().SetNodeConfig(nodeId, "showPluginEditor", "1");
                return;
            }

            mPluginHostOpenEditorAfterLoadNode = nodeId;
            mSession.Commands().SetNodeResource(nodeId, "plugin", id, 0);
            NoteChainEdit();
            Mark(kPage);
        };

        auto star = std::make_shared<IconButton>(mTheme, mIcons, fav ? "ui-heart-filled" : "ui-heart");
        star->Size(26, 26).IconSize(13).Ink(fav ? mTheme.Accent() : mTheme.TextMuted());
        star->onClick = [this, id = p->id, favourites] {
            auto next = favourites;

            if (!next.erase(id))
            {
                next.insert(id);
            }

            mSession.Commands().SetSetting(kFavouritesSetting,
                                           nlohmann::json(std::vector<std::string>(next.begin(), next.end())));
            Mark(kPage);
        };
        star->AccessName(fav ? Tr("common.removeFromFavourites") : Tr("common.addToFavourites"));

        // Out of the library, the file left where it is (.plugin-host-remove-btn).
        auto remove = std::make_shared<IconButton>(mTheme, mIcons, "ui-close");
        remove->Size(26, 26).IconSize(11).Ink(mTheme.TextMuted());
        remove->AccessName(Tr("effects.removeFromLibrary", {{"name", p->name}}));
        remove->onClick = [this, nodeId, id = p->id, pluginName = p->name] {
            OpenConfirm(Tr("common.removePlugin"),
                        Tr("effects.removeFromYourPluginLibrary", {{"resourceName", pluginName}}), Tr("common.remove"),
                        [this, nodeId, id] {
                            const auto* n = SelectedNode();
                            const auto* now = n != nullptr && n->id == nodeId ? SlotRef(*n, 0) : nullptr;

                            // Not in use by the preset when the library lets it go.
                            if (now != nullptr && now->resourceId == id)
                            {
                                mSession.Commands().SetNodeResource(nodeId, "plugin", {}, 0);
                            }

                            mSession.Commands().ForgetLibraryResource("plugin", id);
                        });
        };
        rows.push_back(FixedHeight(
            kRowHeight, Row({row, HGap(4), Middle(FixedWidth(26, star)), HGap(2), Middle(FixedWidth(26, remove))})));
    }

    if (rows.empty())
    {
        const std::string emptyText = mPluginHostFavouritesOnly ? Tr("effects.noFavouritePluginsYetClick")
                                                                : Tr("effects.noPluginsFoundSoundshedGuitar");
        auto none = std::make_shared<Text>(mTheme, emptyText, 11.5f);
        none->Colour(mTheme.TextMuted());
        rows.push_back(FixedHeight(30, Pad(8, 0, 8, 0, none)));
    }

    std::vector<Ptr> column{FixedHeight(28, top), VGap(8), FixedHeight(26, filterBar), VGap(6)};

    // Why the plugin did not load, over the list (.plugin-host-load-error), while it is still
    // the one picked.
    if (!loadFailure.empty())
    {
        auto title = std::make_shared<Text>(mTheme, Tr("effects.pluginLoadError"), 11.0f, Weight::SemiBold);
        title->Colour(el::rgba(255, 170, 160, 255));
        auto detail = std::make_shared<Text>(mTheme, loadFailure, 11.0f);
        detail->Colour(mTheme.TextSecondary());
        column.push_back(FixedHeight(
            kPluginErrorHeight, Over(Pad(10, 6, 10, 6, Col({FixedHeight(16, title), FixedHeight(16, detail)})),
                                     el::share(Surface(el::rgba(196, 59, 59, 40), el::rgba(196, 59, 59, 140), 6.0f)))));
        column.push_back(VGap(8));
    }

    constexpr float kListBoxHeight = 210.0f;
    const bool hadScroll = !mPluginHostScroll.expired();
    const std::size_t rowCount = rows.size();
    auto listContent = Pad(0, 0, 14, 0, Col(std::move(rows)));
    auto listScroll = KeptVScroll(std::move(listContent), mPluginHostScroll);

    // On first open of a node, scroll the currently selected plugin into view if it lies below
    // the initial viewport.
    if (!hadScroll && selectedRowIndex > 0)
    {
        const float totalHeight = static_cast<float>(rowCount) * kRowHeight;
        const float viewportHeight = kListBoxHeight - 8.0f;
        const float travel = totalHeight - viewportHeight;

        if (travel > 1.0f)
        {
            const float targetTop =
                std::max(0.0f, (static_cast<float>(selectedRowIndex) + 0.5f) * kRowHeight - viewportHeight * 0.5f);

            if (auto port = mPluginHostScroll.lock())
            {
                port->valign(std::clamp(static_cast<double>(targetTop / travel), 0.0, 1.0));
            }
        }
    }

    auto listSurface =
        Over(Pad(4, 4, 4, 4, std::move(listScroll)), el::share(Surface(mTheme.Surface(), mTheme.Border(), 6.0f)));
    column.push_back(FixedHeight(kListBoxHeight, std::move(listSurface)));
    return Col(std::move(column));
}

Ptr Shell::BuildBlendInfo(const guitarfx::GraphNode& node)
{
    // The web UI's blend block (signalPathBlend.ts renderBlendInfoHtml): the blend's name and
    // how many models it holds, and the node's own choice of blend mode beside the blend's.
    const std::string nodeId = node.id;
    const auto blendIt = node.config.find("blendId");
    const std::string blendId = blendIt != node.config.end() ? blendIt->second : std::string();
    const BlendSummary* blend = nullptr;

    for (const auto& b : mState.blends)
    {
        if (b.id == blendId)
        {
            blend = &b;
        }
    }

    const auto overrideIt = node.config.find("blendModeOverride");
    const std::string modeOverride =
        overrideIt != node.config.end() && (overrideIt->second == "snap" || overrideIt->second == "interpolate")
            ? overrideIt->second
            : std::string();
    const auto modeName = [](const std::string& mode) {
        return mode == "snap" ? std::string(Tr("common.snap")) : std::string(Tr("common.interpolate"));
    };
    const std::string definitionMode = blend != nullptr ? blend->blendMode : "interpolate";

    auto heading = std::make_shared<Text>(mTheme, TrUpper("common.blend"), 10.0f, Weight::SemiBold);
    heading->Colour(mTheme.TextMuted()).Fixed(true);
    std::string title = blend != nullptr ? blend->name : Tr("blends.blendNotFound");

    if (blend != nullptr)
    {
        title += Tr("effects.models", {{"count", blend->modelCount}});
    }

    auto name = std::make_shared<Text>(mTheme, title, 12.0f, Weight::SemiBold);
    name->Colour(blend != nullptr ? mTheme.Ink() : mTheme.Error());

    std::vector<Ptr> row{heading, HGap(10), name};

    if (blend != nullptr)
    {
        auto mode = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Chip);
        mode->Size(150, 26)
            .Label(modeOverride.empty() ? Tr("common.default2", {{"value", modeName(definitionMode)}})
                                        : modeName(modeOverride),
                   11.0f)
            .Caret(true);
        mode->onClick = [this, nodeId, modeOverride, definitionMode, modeName, m = mode.get()] {
            std::vector<MenuItem> items;
            const std::pair<std::string, std::string> choices[] = {
                {Tr("common.default2", {{"value", modeName(definitionMode)}}), ""},
                {Tr("common.interpolate"), "interpolate"},
                {Tr("common.snap"), "snap"}};

            for (const auto& [text, value] : choices)
            {
                items.push_back({text, modeOverride == value, false, [this, nodeId, value] {
                                     mSession.Commands().SetNodeConfig(nodeId, "blendModeOverride", value);
                                     NoteChainEdit();
                                 }});
            }

            OpenDropdown(m->Bounds(), std::move(items), 170.0f);
        };
        row.push_back(HGap(8));
        row.push_back(FixedWidth(150, mode));
    }

    // Under it, the model playing or the two being mixed, as the knobs turn
    // (formatBlendMatchLine); missing, what the node does meanwhile.
    auto note = std::make_shared<Text>(mTheme, "", 11.0f);
    note->Colour(mTheme.TextMuted());
    mLive.Bind(
        note,
        [this, nodeId] {
            const auto* n = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;
            const auto* b = n != nullptr ? FindNodeBlend(mState, *n) : nullptr;
            return b != nullptr ? BlendMatchLine(mState, *n, *b) : std::string(Tr("blends.thisNodePlaysItsInput"));
        },
        &Text::Set);
    return Col({FixedHeight(26, Row(row)), VGap(4), FixedHeight(16, note)});
}

Ptr Shell::BuildIrList(const guitarfx::GraphNode& node)
{
    // The web UI's IR list between the IR Cabinet's slots (paramsPanel/irSlotList.ts). Closed, a
    // button with the list's icon. Open: whose list it is (IR A's or IR B's: the library, in the
    // category of the IR that slot plays, as its previous and next step through it), the list's
    // title and count, a filter, and the rows, each marked with the slots that play it and with
    // A and B to load it into either. Hidden or shown for every cabinet at once; whose list and
    // the filter are kept per cabinet. Its height is the one EffectPage.cpp lays it out at:
    // 29 closed, 8 + 26 + 6 + 14 + 6 + 24 + 6 + 220 + 8 = 318 open.
    const std::string nodeId = node.id;
    auto& listState = IrListStates()[nodeId];
    const auto toggleList = [this, nodeId] {
        mShowIrList = !mShowIrList;

        if (mShowIrList)
        {
            IrListStates()[nodeId].sourceSlot = 0; // every slot's list is the library's here
        }

        mEffectSignature.clear();
        Mark(kPage);
    };

    if (!mShowIrList)
    {
        auto toggle = std::make_shared<IrListButton>(mTheme, mIcons, IrListButton::Kind::Toggle);
        toggle->onClick = toggleList;
        return Row({Stretch(), toggle, Stretch()});
    }

    const auto listFor = [this](const guitarfx::GraphNode& n, int slot) {
        const auto* ref = SlotRef(n, slot);
        return OrderedResources(mState, "ir", ref != nullptr ? ref->resourceId : std::string());
    };
    const int source = std::clamp(listState.sourceSlot, 0, 1);

    // The header: whose list, then the cross that closes it.
    std::vector<Ptr> header;

    for (int slot = 0; slot < 2; ++slot)
    {
        auto tab = std::make_shared<IrListButton>(
            mTheme, mIcons, IrListButton::Kind::Source,
            Tr("effects.library", {{"slot", std::string(slot == 0 ? Tr("common.irA") : Tr("common.irB"))}}),
            slot == source);
        tab->onClick = [this, nodeId, slot] {
            IrListStates()[nodeId].sourceSlot = slot;
            IrListStates()[nodeId].scroll.reset(); // another slot's list, from its top
            mEffectSignature.clear();
            Mark(kPage);
        };
        header.push_back(tab);
        header.push_back(HGap(slot == 0 ? 4.0f : 6.0f));
    }

    auto close = std::make_shared<IrListButton>(mTheme, mIcons, IrListButton::Kind::Close);
    close->onClick = toggleList;
    header.push_back(close);

    const auto list = listFor(node, source);
    auto title = std::make_shared<Text>(mTheme, Tr("common.library"), 11.0f);
    title->Colour(mTheme.TextSecondary()).Fixed(true);
    auto count = std::make_shared<Text>(mTheme, std::to_string(list.size()), 11.0f);
    count->Colour(mTheme.TextSecondary().opacity(mTheme.TextSecondary().alpha * 0.7f));

    // The rows, refilled in place as the filter is typed into, so the field keeps its focus.
    auto rowsSlot = MakeSlot();
    const auto fillRows = [this, nodeId, listFor, rowsSlot = std::weak_ptr<Slot>(rowsSlot)](bool relayout) {
        const auto slot = rowsSlot.lock();
        const auto* n = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;

        if (!slot || n == nullptr)
        {
            return;
        }

        const auto& state = IrListStates()[nodeId];
        const auto items = listFor(*n, std::clamp(state.sourceSlot, 0, 1));
        const auto needle = Lower(state.query);
        const auto* a = SlotRef(*n, 0);
        const auto* b = SlotRef(*n, 1);
        const auto plays = [](const guitarfx::ResourceRef* ref, const LibraryResource& r) {
            return ref != nullptr && ((!ref->resourceId.empty() && ref->resourceId == r.id) ||
                                      (ref->IsFilePath() && guitarfx::util::PathToUtf8(ref->filePath) == r.filePath));
        };
        const auto message = [this](const std::string& text) -> Ptr {
            auto t = std::make_shared<Text>(mTheme, text, 11.0f);
            t->Colour(mTheme.TextSecondary());
            return FixedHeight(30, PadXY(8, 0, t));
        };

        std::vector<Ptr> rows;
        std::size_t shown = 0;

        for (const auto* r : items)
        {
            const std::string label = r->name.empty() ? r->id : r->name;

            if (!needle.empty() && Lower(label).find(needle) == std::string::npos)
            {
                continue;
            }

            if (++shown > kIrListMaxRows)
            {
                continue; // counted for the message under the rows
            }

            const bool inA = plays(a, *r);
            const bool inB = plays(b, *r);
            auto name = std::make_shared<Text>(mTheme, label, 11.0f);
            name->Colour(mTheme.Text());
            std::vector<Ptr> cells{name};

            for (const auto& [letter, loaded] : {std::pair{"A", inA}, std::pair{"B", inB}})
            {
                if (loaded)
                {
                    cells.push_back(HGap(4));
                    cells.push_back(Middle(std::make_shared<LoadedBadge>(mTheme, letter)));
                }
            }

            for (int slot = 0; slot < 2; ++slot)
            {
                const std::string slotName = slot == 0 ? Tr("common.irA") : Tr("common.irB");
                auto assign =
                    std::make_shared<IrListButton>(mTheme, mIcons, IrListButton::Kind::Assign, slot == 0 ? "A" : "B");
                assign->AccessName(Tr("effects.loadInto2", {{"slotName", slotName}, {"label", label}}));
                assign->onClick = [this, nodeId, id = r->id, slot] {
                    mSession.Commands().SetNodeResource(nodeId, "ir", id, slot);
                    NoteChainEdit();
                };
                cells.push_back(HGap(4));
                cells.push_back(Middle(assign));
            }

            Ptr row = Pad(8, 2, 4, 2, Row(cells));

            // A row a slot plays takes the accent's tint.
            if (inA || inB)
            {
                row = Over(row,
                           Rounded(mTheme.Accent().opacity(0.14f), RadiusSm(mTheme), std::make_shared<el::element>()));
            }

            rows.push_back(FixedHeight(26, row));
            rows.push_back(VGap(2));
        }

        if (shown == 0)
        {
            rows.push_back(message(items.empty() ? Tr("effects.noIrsInThisList") : Tr("effects.noIrsMatchTheFilter")));
        }
        else if (shown > kIrListMaxRows)
        {
            rows.push_back(
                message(Tr("effects.showingOfFilterToNarrow", {{"shown", kIrListMaxRows}, {"count", shown}})));
        }

        Fill(*slot, KeptVScroll(Col(rows), IrListStates()[nodeId].scroll));

        if (relayout)
        {
            mSession.View().layout();
            mSession.View().refresh();
        }
    };
    fillRows(false);

    auto [filterElement, filterBox] = el::input_box(Tr("common.filter"), Font(Weight::Regular).size(11.0f), 1.0f);
    filterBox->set_text(listState.query);
    filterBox->on_text = [nodeId, fillRows](std::string_view text) {
        auto& state = IrListStates()[nodeId];
        state.query = std::string(text);
        state.scroll.reset(); // a new filter starts at the top
        fillRows(true);
    };
    auto filter = Over(PadXY(8, 0, Middle(el::share(std::move(filterElement)))),
                       el::share(Surface(mTheme.Input(), mTheme.BorderStrong(), RadiusSm(mTheme))));

    // The open list (.ir-slot-list.is-open): an inset panel, 8 px inside, its parts 6 apart.
    return Over(Pad(8, 8, 8, 8,
                    Col({FixedHeight(26, Row(header)), VGap(6), FixedHeight(14, Row({title, HGap(4), count})), VGap(6),
                         FixedHeight(24, filter), VGap(6), FixedHeight(220, rowsSlot)})),
                std::make_shared<SkinBox>(mTheme, &ControlSkin::group));
}
} // namespace nanoq::ui
