// The model and IR chooser, as the web UI's resource browser (ui-components/modals/
// resource-browser-modal.html, ts/resourceBrowser/): a dialog with three sources for a node's
// slot - the library, a Folder on disk, and Tone 3000 through Soundshed's relay. A click
// loads the choice into the node at once, so it can be heard; OK keeps it, Cancel puts back what
// the slot held.
//
// - Library: the library's entries of the slot's type, by category, with a search and a
//   category filter; File... asks the engine for a file dialog.
// - Folder: the folders the user added (the web UI's setting, so both products share them),
//   listed by the engine (listResourceFolder). A file is heard where it is; OK adds it to the
//   library in place (saveLocalLibraryResource), or picks the library entry it already is.
//   "Identify on Tone3000" finds which Tone3000 tone listed files come from, up to 50 at a time, and files of
//   one tone are drawn as one group (uiclient/FolderToneLookup.h).
// - Tone 3000: a search by gear, sort and architecture; a tone opens to its models; Select
//   downloads one, stores it in the library and loads it (ToneService::ImportTone3000).

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/library/ResourceBrowserParts.h"
#include "ui/library/ResourceRow.h"
#include "ui/library/Tone3000AudioPanel.h"
#include "ui/widgets/VirtualList.h"

#include "dsp/EffectGuids.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/FolderToneLookup.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/ResourceIndex.h"
#include "uiclient/ResourceThumbnails.h"
#include "uiclient/TonesBrowse.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <map>
#include <set>
#include <optional>
#include <cctype>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
namespace t3 = guitarfx::uiclient::tone3000;

using namespace resource_browser;

namespace
{
// The Folder list's rows (BrowserRow::limits): a folder's, and a file's or tone's with its
// picture; the gap between them and the rows made beyond the window, as virtualList.ts has.
constexpr float kFolderRowHeight = 36.0f;
constexpr float kFileRowHeight = 48.0f;
constexpr float kFolderRowGap = 2.0f;
constexpr std::size_t kFolderOverscan = 6;
} // namespace

/// What a slot's browser had when it closed, put back when it opens again: the tab, the
/// library's filters, and the Tone3000 search with its results and open tone (so reopening asks
/// Tone3000 nothing). The library category is not: each open starts on the slot's own.
struct ResourceBrowserMemory
{
    int tab = 0; // the Tab below
    std::string query, arch, creator;
    std::vector<std::string> tags;
    bool favouritesOnly = false;
    std::map<std::string, bool> openPacks;
    std::string t3Query, t3Gear, t3Sort = "downloads-all-time", t3Arch;
    int t3Page = 1, t3Pages = 1;
    std::vector<t3::Tone> t3Tones;
    std::string t3Open;
    std::vector<t3::Model> t3Models;
    bool t3Favourites = false;
    std::optional<std::chrono::system_clock::time_point> t3FetchedAt;

    // What the slot's previous and next walk: the list its choice was last picked from.
    int stepFrom = 0;                                            // the Tab it was picked on
    std::vector<ResourceFolderListing::File> folderFiles;        // the Folder list then shown
    std::string sessionFolderRootId;                             // last folder root browsed this session
    std::string sessionFolderPath;                               // last folder path browsed this session
    std::map<std::string, float> folderScrollPositions;          // saved scroll offsets per folder path
    std::map<std::string, std::string> lastVisitedChildByParent; // parent -> last entered subfolder
    std::map<std::string, std::vector<t3::Model>> t3ModelsByTone;
    std::string t3ModelsArch;            // the architecture filter t3ModelsByTone was listed under
    std::optional<std::string> category; // the library category the browser last showed ("" all)
    bool stepping = false;               // a Tone3000 step fetching or importing

    // A tone's models as `arch` lists them; those another architecture listed go.
    void RememberModels(const std::string& toneId, const std::string& arch, std::vector<t3::Model> models)
    {
        if (t3ModelsArch != arch)
        {
            t3ModelsByTone.clear();
            t3ModelsArch = arch;
        }

        t3ModelsByTone[toneId] = std::move(models);
    }

    [[nodiscard]] const std::vector<t3::Model>* ModelsOf(const std::string& toneId, const std::string& arch) const
    {
        const auto it = t3ModelsArch == arch ? t3ModelsByTone.find(toneId) : t3ModelsByTone.end();
        return it != t3ModelsByTone.end() ? &it->second : nullptr;
    }
};

namespace
{
// The architecture a tone's models are asked for: the filter's, for a model.
std::string ListedArch(const std::string& resourceType, const std::string& arch)
{
    return resourceType == "nam" ? arch : std::string();
}

// The filter a library entry's own architecture opens Tone 3000 on (openSourceTone); any for
// another.
std::string SourceArch(const std::string& resourceType, const std::string& arch)
{
    return resourceType == "nam" && (arch == "1" || arch == "2" || arch == "custom") ? arch : std::string();
}

std::string FormatArchitectureBadge(const std::string& arch)
{
    if (arch.empty())
    {
        return {};
    }

    if (arch == "custom" || arch == "Custom")
    {
        return "Custom";
    }

    return arch.front() == 'A' || arch.front() == 'a' ? arch : "A" + arch;
}
} // namespace

void Shell::OpenResourceBrowser(const std::string& nodeId, const std::string& resourceType, int resourceIndex,
                                std::function<void(const std::string& resourceId)> onPick, const std::string& title,
                                const std::string& category)
{
    // With onPick the chooser only picks a library entry for the caller (the Simple Cabinet's
    // Match an IR): nothing is loaded into the node, and only the library is offered, filtered
    // to `category` (the web UI's libraryCategoryHint).
    const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;

    if (node == nullptr)
    {
        return;
    }

    enum class Tab
    {
        Library,
        Folder,
        Tone3000
    };

    struct Browser
    {
        std::string nodeId, resourceType;
        int index = -1;
        SlotRole role;
        guitarfx::ResourceRef original;
        bool hadOriginal = false;
        bool previewed = false;
        std::string selectedId, selectedPath; // the choice being heard
        Tab tab = Tab::Library;

        std::string query, category; // Library
        std::string arch, creator;   // "" for all
        std::vector<std::string> tags;
        bool favouritesOnly = false;
        std::map<std::string, bool> openPacks;               // a pack the user opened or closed
        std::map<std::string, std::string> openPackSections; // "models" | "details" per open pack
        std::string filter;                                  // Folder
        std::string folderScope = "folder";                  // "folder" | "subfolders" | "all"
        std::string folderSort = "name";                     // "name" | "modified" | "size" | "library"
        std::uint64_t folderQuerySeq = 0;
        std::string rootId;
        // The files the Folder list shows after its filter: what "Identify on Tone3000" looks up.
        std::vector<ResourceFolderListing::File> listedFiles;
        std::shared_ptr<IconButton> lookupButton;
        std::function<void()> updateLookupButton;
        std::string t3Query, t3Gear, t3Sort = "downloads-all-time", t3Arch;
        int t3Page = 1, t3Pages = 1;
        bool t3Loading = false;
        bool t3LookingUp = false; // looking up the selected model's content hash on Tone3000
        std::string t3Error;
        std::vector<t3::Tone> t3Tones;
        std::string t3Open;    // the tone showing its models
        std::string t3Hearing; // a Tone3000 model being auditioned (previewRemoteResource), not imported
        std::optional<t3::Tone> t3HearingTone;
        std::optional<t3::Model> t3HearingModel;
        std::vector<t3::Model> t3Models;
        bool t3ModelsLoading = false;
        int t3ModelsGeneration = 0; // bumped by an architecture change: older model lists are dropped
        std::string t3ModelsError;  // why the open tone's models could not be listed
        bool t3Favourites = false;  // Browse | Favourites
        bool t3AudioMode = false;   // Browse | By Audio | Favourites (NAM only)
        std::shared_ptr<Tone3000AudioSearchState> t3Audio = std::make_shared<Tone3000AudioSearchState>();
        std::string t3Section = "models"; // the open tone's Models | Details
        bool t3HearingLoading = false;    // the heard model's download still on its way
        std::string t3BulkTone;           // the tone Import All is working through
        std::size_t t3BulkTotal = 0;
        int t3Sequence = 0; // bumped by every search: an older answer is dropped
        std::optional<std::chrono::system_clock::time_point> t3FetchedAt;
        bool t3ControlsTwoRows = false; // Tone 3000 search over filters on a narrow window
        bool open = true;               // until the dialog closes

        SlotPtr tabs = MakeSlot(), controls = MakeSlot(), list = MakeSlot(), footer = MakeSlot();
        SlotPtr pager = MakeSlot();             // Tone 3000's Refresh + Prev / Page / Next, under its list
        std::weak_ptr<el::element> selectedRow; // the Library row of the choice, brought into view on open
        std::function<void()> fillTabs, fillControls, fillList, fillFooter, showSelected;
        std::string pendingRevealId; // library row to scroll into view once its Tone3000 match regroups it
        std::function<void(int, bool)> searchTone3000;
        std::shared_ptr<el::basic_input_box> searchBox, filterBox, t3Box;
        Ptr searchElement, filterElement, t3Element;
        std::vector<Subscription> subscriptions;
        int toneListener = 0;
        // The Tone3000 pictures the Library and Folder rows show (uiclient/ResourceThumbnails.h).
        std::unique_ptr<ResourceThumbnailFetcher> thumbnails;
        std::function<std::shared_ptr<artist::image>(const std::string&)> thumbnailFor;
        std::weak_ptr<Browser> self;
        std::function<void(const std::string&)> onPick; // pick only: what to do with the choice
        bool controlsTwoRows = false;                   // the Library's search over its filters, on a narrow window
        int pickedFrom = -1;                            // the Tab the choice being heard came from; -1 for none kept
        std::string expandedId;                         // the Library row showing its details (its (i))
        std::string expandedPath;                       // the Folder row showing its details
        std::weak_ptr<VirtualList> folderRows;          // the Folder list shown, its scroll kept by a rebuild
        std::string folderRowsKey;                      // its folder and filter: another starts at the top
        bool pendingRestoreScroll = false;              // restore saved scroll offset for the next listing
        bool tagBar = false;                            // the Library's tag chips are showing
        std::size_t librarySignature = 0;               // what the library held when the list was last drawn
        // Opens a tone on the Tone 3000 tab with its models (a source tone, a details panel's link).
        std::function<void(const t3::Tone&, const std::string& architecture)> openSource;
    };

    auto state = std::make_shared<Browser>();
    auto* b = state.get();
    b->self = state;
    b->nodeId = nodeId;
    b->resourceType = resourceType;
    b->index = resourceIndex;
    b->role = RoleFor(mState, *node, resourceType, resourceIndex);
    b->onPick = std::move(onPick);
    b->thumbnails = std::make_unique<ResourceThumbnailFetcher>(mSession.Client(), mSession.Tones());
    // A library entry's tone picture: the cached file, else the download while it arrives.
    b->thumbnailFor = [this, b](const std::string& resourceId) -> std::shared_ptr<artist::image> {
        const auto* picture = b->thumbnails ? b->thumbnails->Find(b->resourceType, resourceId) : nullptr;

        if (picture == nullptr)
        {
            return nullptr;
        }

        return !picture->path.empty() ? CachedThumbnail(picture->path) : RemoteImage(picture->fetchUrl);
    };
    const auto slot = static_cast<std::size_t>(std::max(0, resourceIndex));

    if (!b->onPick && slot < node->resources.size())
    {
        b->original = node->resources[slot];
        b->hadOriginal = b->original.IsLibraryRef() || b->original.IsFilePath();
        b->selectedId = b->original.resourceId;
        b->selectedPath = guitarfx::util::PathToUtf8(b->original.filePath);
    }

    // What this slot's browser had last time; the first time, Tone3000 searches the slot's gear
    // (A2 captures for a model).
    const bool tone3000On = IsFeatureEnabled(mState, Feature::Tone3000);
    auto& memorySlot = mResourceBrowserMemory[resourceType + ":" + b->role.context + (b->onPick ? ":pick" : "")];

    if (!memorySlot)
    {
        memorySlot = std::make_shared<ResourceBrowserMemory>();
        memorySlot->t3Gear = b->role.gear;
        memorySlot->t3Arch = resourceType == "nam" ? "2" : "";
    }

    const auto memory = memorySlot;
    b->tab = static_cast<Tab>(std::clamp(memory->tab, 0, 2));
    b->tab = b->onPick || (b->tab == Tab::Tone3000 && !tone3000On) ? Tab::Library : b->tab;
    b->query = memory->query;
    b->arch = memory->arch;
    b->creator = memory->creator;
    b->tags = memory->tags;
    b->favouritesOnly = memory->favouritesOnly;
    b->openPacks = memory->openPacks;
    b->t3Query = memory->t3Query;
    b->t3Gear = memory->t3Gear;
    b->t3Sort = memory->t3Sort;
    b->t3Arch = memory->t3Arch;
    b->t3Page = memory->t3Page;
    b->t3Pages = memory->t3Pages;
    b->t3Tones = memory->t3Tones;
    b->t3Open = memory->t3Open;
    b->t3Models = memory->t3Models;
    b->t3Favourites = memory->t3Favourites;
    b->t3FetchedAt = memory->t3FetchedAt;

    if (resourceType == "nam")
    {
        b->t3Audio->SetDefaultGear(b->t3Gear);
    }

    // The library opens on the slot's category (the reverb IR on reverbs, Neural FX on pedals),
    // or on everything when the library has none; on the chosen entry's own when it is elsewhere.
    {
        const auto available = LibraryCategories(mState, resourceType);
        const auto hint = !category.empty()      ? category
                          : resourceType == "ir" ? std::string(b->role.gear == "space" ? "reverb" : "cab")
                                                 : b->role.gear;
        b->category = ResolveLibraryCategoryFromHint(hint, available).value_or(std::string());
        const auto* chosen = b->selectedId.empty() ? nullptr : mState.FindLibraryResource(resourceType, b->selectedId);
        const auto chosenCategory = chosen == nullptr          ? std::string()
                                    : chosen->category.empty() ? std::string("Uncategorized")
                                                               : chosen->category;

        if (chosen != nullptr && !b->category.empty() && b->category != chosenCategory)
        {
            const bool held = std::find(available.begin(), available.end(), chosenCategory) != available.end();
            b->category = held ? chosenCategory : std::string();
        }
    }

    // A model imported from Tone3000 opens on the tone it came from, its models listed.
    std::optional<t3::Tone> sourceTone;
    std::string sourceArch;

    if (!b->onPick && tone3000On && !b->selectedId.empty())
    {
        if (const auto* chosen = mState.FindLibraryResource(resourceType, b->selectedId))
        {
            sourceTone = t3::SourceToneOf(*chosen);
            const auto arch = MetaText(chosen->metadata, "architectureVersion");
            sourceArch = arch;

            if (sourceTone)
            {
                b->tab = Tab::Tone3000;
                b->t3Query.clear();
                b->t3Arch = SourceArch(resourceType, arch);
                b->t3Page = b->t3Pages = 1;

                // Already open from last time, under the same architecture: nothing to ask.
                if (b->t3Open == sourceTone->id && !b->t3Models.empty() && b->t3Tones.size() == 1 &&
                    b->t3Tones.front().id == sourceTone->id && memory->t3Arch == b->t3Arch)
                {
                    sourceTone.reset();
                }
                else
                {
                    b->t3Tones = {*sourceTone};
                    b->t3Open = sourceTone->id;
                    b->t3Models.clear();
                    b->t3ModelsLoading = true;
                }
            }
        }
    }

    // Everything below runs on the UI thread; a refill asked for from inside a list waits for
    // the click that asked to finish (the row it replaces must outlive its own handler).
    const auto later = [this](std::weak_ptr<Browser> weak, auto member) {
        mSession.View().post([alive = std::weak_ptr<bool>(mAlive), weak, member] {
            if (const auto st = weak.lock(); st && alive.lock() && (st.get()->*member))
            {
                (st.get()->*member)();
            }
        });
    };
    const auto refillList = [later, weak = std::weak_ptr<Browser>(state)] { later(weak, &Browser::fillList); };

    auto& commands = mSession.Commands();
    const auto preview = [this, b](const std::string& id, const std::string& path) {
        // A choice from the library or a folder ends a Tone3000 audition, the slot taking it.
        if (!b->t3Hearing.empty())
        {
            mSession.Commands().CancelPreviewResource(b->nodeId, b->index, false);
            b->t3Hearing.clear();
            b->t3HearingTone.reset();
            b->t3HearingModel.reset();
        }

        b->previewed = true;
        b->selectedId = id;
        b->selectedPath = path;
        b->pickedFrom = static_cast<int>(b->tab);

        if (b->onPick)
        {
            b->fillFooter();
            return;
        }

        if (!id.empty())
        {
            mSession.Commands().SetNodeResource(b->nodeId, b->resourceType, id, b->index);
        }
        else
        {
            mSession.Commands().SetNodeResourceFile(b->nodeId, b->resourceType, path, b->index);
        }

        b->fillFooter();
    };

    // ── Library ─────────────────────────────────────────────────────────────────
    // The web UI's Library tab (resourceBrowser.ts), from uiclient::ResourceIndex: each file
    // once, the filters, favourites first, and packs grouped when that is on.
    const auto libraryFilter = [b] {
        ResourceFilter filter;
        filter.query = b->query;
        filter.category = b->category.empty() ? std::string("all") : b->category;
        filter.architecture = b->arch.empty() ? std::string("all") : b->arch;
        filter.creator = b->creator.empty() ? std::string("all") : b->creator;
        filter.tags = b->tags;
        filter.favouritesOnly = b->favouritesOnly;
        return filter;
    };
    const auto libraryList = [this, b, preview, refillList, libraryFilter]() -> Ptr {
        const auto entries = FilterLibrary(mState, b->resourceType, libraryFilter(), b->selectedId);

        // Which tone pictures these show: asked once a session for each (the answer redraws).
        std::vector<std::string> ids;

        for (const auto* r : entries)
        {
            ids.push_back(r->id);
        }

        if (b->thumbnails)
        {
            b->thumbnails->Request(b->resourceType, ids);
        }

        // The one row a model or an IR is listed as (Shell::MakeResourceRow), in pick mode: a click
        // previews it in the slot, a double click or Enter takes it, and its menu and its actions
        // are the page's. `packTitle` is its pack's, when it is listed under one.
        const auto rowFor = [this, b, preview, refillList](const LibraryResource* r, const std::string& packTitle) {
            RowSpec spec;
            spec.type = b->resourceType;
            spec.entry = r;
            spec.pick = true;
            spec.selected = r->id == b->selectedId || (!b->selectedPath.empty() && r->filePath == b->selectedPath);
            spec.groupMember = !packTitle.empty();
            spec.packTitle = packTitle;
            spec.picture = [b, id = r->id] { return b->thumbnailFor ? b->thumbnailFor(id) : nullptr; };
            spec.onClick = [preview, refillList, id = r->id] {
                preview(id, {});
                refillList();
            };
            spec.onListen = spec.onClick;
            spec.onConfirm = [this, b, preview, id = r->id] {
                preview(id, {});
                auto pick = b->onPick;
                CloseOverlay();

                if (pick)
                {
                    pick(id);
                }
            };
            // The details open under the row.
            spec.onDetails = [b, refillList, id = r->id] {
                b->expandedId = b->expandedId == id ? std::string() : id;
                refillList();
            };
            auto row = MakeResourceRow(spec);

            if (spec.selected)
            {
                b->selectedRow = row;
            }

            return row;
        };

        std::vector<Ptr> rows;
        // The row and, while its (i) is on, its details under it.
        const float listWidth = std::min(944.0f, ViewSize().x - 16.0f) - 32.0f - 10.0f;
        const bool tone3000On = !b->onPick && IsFeatureEnabled(mState, Feature::Tone3000);
        const auto withDetails = [this, b, listWidth, tone3000On, refillList](Ptr row,
                                                                              const LibraryResource* r) -> Ptr {
            if (b->expandedId != r->id)
            {
                return row;
            }

            std::function<void()> openTone;

            if (const auto tone = tone3000On ? t3::SourceToneOf(*r) : std::nullopt)
            {
                openTone = [b, tone = *tone, arch = MetaText(r->metadata, "architectureVersion")] {
                    if (b->openSource)
                    {
                        b->openSource(tone, arch);
                    }
                };
            }

            const auto onMatched = [b, refillList](const std::string& resourceId, const std::string& toneId) {
                const std::string packKey = "tone:" + toneId;
                b->openPacks[packKey] = true;
                b->openPackSections[packKey] = "models";
                b->selectedId = resourceId;
                b->expandedId = resourceId;
                b->pendingRevealId = resourceId;
                refillList();

                if (b->showSelected)
                {
                    b->showSelected();
                }
            };

            DetailsHooks hooks;
            hooks.onOpenTone = openTone;
            hooks.redraw = refillList;
            hooks.onMatched = onMatched;
            return Col({row, LibraryDetailsPanel(b->resourceType, r->id, listWidth, hooks)});
        };

        if (IsPackGroupingEnabled(mState))
        {
            for (const auto& entry : GroupLibraryByPack(mState, entries))
            {
                if (!entry.pack)
                {
                    const auto* r = entry.items.front();
                    rows.push_back(withDetails(rowFor(r, {}), r));
                    continue;
                }

                // A pack is open while the user leaves it open, and by default when it holds the
                // choice or the list is searched or narrowed to favourites.
                const auto key = entry.pack->key;
                const bool holdsSelected =
                    std::any_of(entry.items.begin(), entry.items.end(),
                                [b](const LibraryResource* r) { return r->id == b->selectedId; });
                const auto toggled = b->openPacks.find(key);
                const bool open = toggled != b->openPacks.end()
                                      ? toggled->second
                                      : (holdsSelected || !b->query.empty() || b->favouritesOnly);
                // Drawn as a Tone3000 result's tone is: picture, title over "by … · N models",
                // and the chevron on the right, so its picture lines up with every row's.
                std::vector<std::string> members, creators;

                for (const auto* r : entry.items)
                {
                    members.push_back(r->id);
                    creators.push_back(CreatorOf(r->metadata));
                }

                auto head = std::make_shared<BrowserRow>(mTheme, mIcons, entry.pack->title,
                                                         GroupMetaLine(creators, entry.items.size(), b->resourceType));
                head->note = open ? "\xE2\x96\xB4" : "\xE2\x96\xBE";

                // The first of its models with a tone picture lends it to the group's caption.
                head->picture = [b, members]() -> std::shared_ptr<artist::image> {
                    for (const auto& id : members)
                    {
                        if (auto image = b->thumbnailFor ? b->thumbnailFor(id) : nullptr)
                        {
                            return image;
                        }
                    }

                    return nullptr;
                };
                head->pictureSlot = true;
                head->onClick = [b, refillList, key, open] {
                    b->openPacks[key] = !open;

                    if (open)
                    {
                        b->openPackSections.erase(key);
                    }

                    refillList();
                };
                rows.push_back(head);

                if (open)
                {
                    const auto secIt = b->openPackSections.find(key);
                    const std::string section = secIt != b->openPackSections.end() ? secIt->second : "models";
                    auto sections = std::make_shared<Segmented>(mTheme, std::vector<std::string>{"Models", "Details"});
                    sections->Select(section == "details" ? 1 : 0);
                    sections->onSelect = [b, refillList, key](int index) {
                        b->openPackSections[key] = index == 1 ? "details" : "models";
                        refillList();
                    };
                    rows.push_back(Pad(16, 4, 0, 4, FixedHeight(30, Row({FixedWidth(170, sections), Stretch()}))));

                    if (section == "details")
                    {
                        std::function<void()> openTone;

                        if (tone3000On)
                        {
                            for (const auto* r : entry.items)
                            {
                                if (const auto tone = t3::SourceToneOf(*r))
                                {
                                    openTone = [b, tone = *tone, arch = MetaText(r->metadata, "architectureVersion")] {
                                        if (b->openSource)
                                        {
                                            b->openSource(tone, arch);
                                        }
                                    };
                                    break;
                                }
                            }
                        }

                        rows.push_back(LibraryPackDetailsPanel(b->resourceType, members, listWidth, openTone));
                    }
                    else
                    {
                        for (const auto* r : entry.items)
                        {
                            rows.push_back(withDetails(rowFor(r, entry.pack->title), r));
                        }
                    }
                }
            }
        }
        else
        {
            for (const auto* r : entries)
            {
                rows.push_back(withDetails(rowFor(r, {}), r));
            }
        }

        if (rows.empty())
        {
            const bool narrowed = !b->query.empty() || !b->category.empty() || !b->arch.empty() ||
                                  !b->creator.empty() || !b->tags.empty() || b->favouritesOnly;
            auto none =
                std::make_shared<Text>(mTheme,
                                       !narrowed ? "The library has none yet."
                                                 : std::string("No ") + (b->resourceType == "ir" ? "IRs" : "models") +
                                                       " match the current filters.",
                                       12.0f);
            none->Colour(mTheme.TextMuted()).Alignment(Text::Align::Centre);
            rows.push_back(FixedHeight(60, none));
        }

        return Col(rows);
    };

    const auto libraryControls = [this, b, &commands, refillList, preview, libraryFilter]() -> Ptr {
        if (!b->searchBox)
        {
            auto [element, box] =
                el::input_box(b->resourceType == "ir" ? "Search IRs\xE2\x80\xA6" : "Search models\xE2\x80\xA6",
                              Font(Weight::Regular), 1.0f);
            b->searchBox = box;
            b->searchElement = el::share(std::move(element));
            b->searchBox->set_text(b->query); // what this slot's browser was searching last
            b->searchBox->on_text = [b](std::string_view text) {
                b->query = std::string(text);

                if (b->fillList)
                {
                    b->fillList(); // the list is its own slot: the box keeps its focus
                }
            };
            b->searchBox->on_enter = [b](std::string_view text) {
                b->query = std::string(text);

                if (b->fillList)
                {
                    b->fillList();
                }

                return true;
            };
        }

        // A drop-down button whose choice refills the controls and the list.
        const auto chooser = [this, b, refillList](const std::string& label, float width,
                                                   std::vector<std::pair<std::string, std::string>> choices,
                                                   std::string* target) {
            auto button = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            button->Size(width, 30).Label(label, 11.0f).Caret(true);
            button->onClick = [this, b, refillList, choices, target, c = button.get()] {
                std::vector<MenuItem> items;

                for (const auto& [text, value] : choices)
                {
                    items.push_back({text, *target == value, false, [b, refillList, target, value] {
                                         *target = value;
                                         b->fillControls();
                                         refillList();
                                     }});
                }

                OpenDropdown(c->Bounds(), std::move(items), 220.0f);
            };
            return button;
        };

        std::vector<std::pair<std::string, std::string>> categories{{"All Categories", ""}};

        for (const auto& name : LibraryCategories(mState, b->resourceType))
        {
            categories.emplace_back(name, name);
        }

        // The filters, and what they take across with their gaps.
        std::vector<Ptr> row{
            chooser(b->category.empty() ? "All Categories" : b->category, 140, categories, &b->category)};
        float filtersWidth = 140.0f;

        if (b->resourceType == "nam")
        {
            row.push_back(HGap(6));
            row.push_back(chooser(b->arch.empty() ? "All Architectures" : b->arch, 128,
                                  {{"All Architectures", ""}, {"A1", "A1"}, {"A2", "A2"}}, &b->arch));
            filtersWidth += 134.0f;
        }

        // Creators and tags: the facets of what the library holds (getResourceLibraryFacets).
        std::vector<const LibraryResource*> all;

        if (const auto it = mState.resources.find(b->resourceType); it != mState.resources.end())
        {
            for (const auto* r : DeduplicateResources(it->second).deduped)
            {
                all.push_back(r);
            }
        }

        const auto facets = LibraryFacets(all);

        if (!facets.creators.empty())
        {
            std::vector<std::pair<std::string, std::string>> creators{{"All Creators", ""}};

            for (const auto& c : facets.creators)
            {
                creators.emplace_back(c, c);
            }

            row.push_back(HGap(6));
            row.push_back(chooser(b->creator.empty() ? "All Creators" : b->creator, 120, creators, &b->creator));
            filtersWidth += 126.0f;
        }

        // Category-scoped, frequency-sorted tag bar + Manage Tags... (shared with Tones > Models & IRs).
        std::vector<guitarfx::uiclient::library_manager::Item> tagScopeItems;

        for (const auto* r : all)
        {
            const std::string cat = r->category.empty() ? std::string("Uncategorized") : r->category;

            if (b->category.empty() || cat == b->category)
            {
                tagScopeItems.push_back({r, b->resourceType});
            }
        }

        const auto tagCounts = guitarfx::uiclient::library_manager::TagCounts(tagScopeItems);

        const auto openPickerTagManager = [this, b, refillList] {
            namespace lm = guitarfx::uiclient::library_manager;
            TagManagerAdapter adapter;
            adapter.title = "Manage tags";
            adapter.subtitle = "Rename, merge or delete the tags on your library.";
            adapter.getTagCounts = [this, b] {
                std::vector<lm::Item> scoped;

                if (const auto it = mState.resources.find(b->resourceType); it != mState.resources.end())
                {
                    for (const auto* r : DeduplicateResources(it->second).deduped)
                    {
                        const std::string cat = r->category.empty() ? std::string("Uncategorized") : r->category;

                        if (b->category.empty() || cat == b->category)
                        {
                            scoped.push_back({r, b->resourceType});
                        }
                    }
                }

                return lm::TagCounts(scoped);
            };
            adapter.isFilterActive = [b](const std::string& tag) {
                return std::find(b->tags.begin(), b->tags.end(), tag) != b->tags.end();
            };
            adapter.isBuiltInTag = [this](const std::string& tag) {
                return lm::IsBuiltInTag(lm::AllItems(mState), tag);
            };
            adapter.onToggleFilter = [b, refillList](const std::string& tag) {
                if (std::find(b->tags.begin(), b->tags.end(), tag) != b->tags.end())
                {
                    std::erase(b->tags, tag);
                }
                else
                {
                    b->tags.push_back(tag);
                }

                if (b->fillControls)
                {
                    b->fillControls();
                }

                refillList();
            };
            adapter.onClearFilters = [b, refillList] {
                b->tags.clear();

                if (b->fillControls)
                {
                    b->fillControls();
                }

                refillList();
            };
            adapter.onRenameTag = [this, b, refillList](const std::string& oldTag, const std::string& newTag) {
                mSession.Commands().BatchUpdateLibraryResources(
                    {{"renameTag", {{"from", oldTag}, {"to", newTag}}}, {"syncLocalIndex", true}});

                if (std::find(b->tags.begin(), b->tags.end(), oldTag) != b->tags.end())
                {
                    std::erase(b->tags, oldTag);

                    if (std::find(b->tags.begin(), b->tags.end(), newTag) == b->tags.end())
                    {
                        b->tags.push_back(newTag);
                    }
                }

                ShowToast("Tag updated", "Renamed \"" + oldTag + "\" \xE2\x86\x92 \"" + newTag + "\".", false);

                if (b->fillControls)
                {
                    b->fillControls();
                }

                refillList();
            };
            adapter.onDeleteTag = [this, b, refillList](const std::string& tag) {
                mSession.Commands().BatchUpdateLibraryResources({{"deleteTag", tag}, {"syncLocalIndex", true}});
                std::erase(b->tags, tag);
                ShowToast("Tag deleted", "Removed \"" + tag + "\" from library resources.", false);

                if (b->fillControls)
                {
                    b->fillControls();
                }

                refillList();
            };
            OpenTagManagerDialog(std::move(adapter));
        };

        Ptr tagBar;
        b->tagBar = !tagCounts.empty() || !b->tags.empty();

        if (b->tagBar)
        {
            const auto chip = [this, b, refillList](const std::string& label, bool on, std::function<void()> act,
                                                    const std::string& tooltip = {}) {
                auto c = std::make_shared<Button>(
                    mTheme, label,
                    [b, refillList, act] {
                        act();
                        b->fillControls();
                        refillList();
                    },
                    Button::Style::Flat);
                c->Selected(on).TextSize(11.0f);

                if (!tooltip.empty())
                {
                    c->Tooltip(tooltip);
                }

                return c;
            };
            std::vector<Ptr> chips{chip("All Tags", b->tags.empty(), [b] { b->tags.clear(); })};
            constexpr std::size_t kMaxInline = 12;
            std::size_t added = 0;

            for (const auto& [tag, count] : tagCounts)
            {
                const bool on = std::find(b->tags.begin(), b->tags.end(), tag) != b->tags.end();

                if (added >= kMaxInline && !on)
                {
                    continue;
                }

                ++added;
                const std::string label =
                    guitarfx::uiclient::library_manager::TruncateTagLabel(tag) + " (" + std::to_string(count) + ")";
                chips.push_back(HGap(2));
                chips.push_back(chip(
                    label, on,
                    [b, tag, on] {
                        if (on)
                        {
                            std::erase(b->tags, tag);
                        }
                        else
                        {
                            b->tags.push_back(tag);
                        }
                    },
                    tag));
            }

            if (tagCounts.size() > kMaxInline)
            {
                chips.push_back(HGap(4));
                auto moreBtn = std::make_shared<Button>(
                    mTheme, "+" + std::to_string(tagCounts.size() - kMaxInline) + " more\xE2\x80\xA6",
                    openPickerTagManager, Button::Style::Flat);
                moreBtn->TextSize(11.0f);
                chips.push_back(moreBtn);
            }

            if (!b->tags.empty())
            {
                chips.push_back(HGap(2));
                chips.push_back(chip("Clear", false, [b] { b->tags.clear(); }));
            }

            chips.push_back(HGap(4));
            auto manageBtn =
                std::make_shared<Button>(mTheme, "Manage Tags\xE2\x80\xA6", openPickerTagManager, Button::Style::Flat);
            manageBtn->TextSize(11.0f);
            chips.push_back(manageBtn);

            tagBar = HScroll(Row(chips));
        }

        // All | Favourites (.resource-browser-favorites-filter).
        auto favourites = std::make_shared<Segmented>(mTheme, std::vector<std::string>{"All", "Favourites"});
        favourites->Select(b->favouritesOnly ? 1 : 0);
        favourites->onSelect = [b, refillList](int index) {
            b->favouritesOnly = index == 1;
            b->fillControls();
            refillList();
        };
        const bool grouped = IsPackGroupingEnabled(mState);
        auto group = std::make_shared<IconButton>(mTheme, mIcons, "ui-group", IconButton::Look::Boxed);
        group->Size(32, 32).IconSize(15).Lit(grouped).Tooltip("Group models from the same pack");
        group->onClick = [this, refillList, grouped] {
            mSession.Commands().SetSetting("resources.library.groupPacks", !grouped);
            refillList();
        };

        // Previous and next through the list as it is drawn, each heard in the chain.
        const auto step = [this, b, preview, refillList, libraryFilter](int delta) {
            const auto order =
                NavigationOrder(mState, FilterLibrary(mState, b->resourceType, libraryFilter(), b->selectedId));

            if (order.empty())
            {
                return;
            }

            const auto at = std::find_if(order.begin(), order.end(),
                                         [b](const LibraryResource* r) { return r->id == b->selectedId; });
            const int count = static_cast<int>(order.size());

            if (at != order.end() && count < 2)
            {
                return;
            }

            const int index = at == order.end()
                                  ? (delta > 0 ? 0 : count - 1)
                                  : ((static_cast<int>(at - order.begin()) + delta) % count + count) % count;
            preview(order[static_cast<std::size_t>(index)]->id, {});
            refillList();
        };
        const auto order =
            NavigationOrder(mState, FilterLibrary(mState, b->resourceType, libraryFilter(), b->selectedId));
        const bool selectedShown =
            std::any_of(order.begin(), order.end(), [b](const LibraryResource* r) { return r->id == b->selectedId; });
        const bool canStep = !order.empty() && !(selectedShown && order.size() < 2);
        auto previous = std::make_shared<IconButton>(mTheme, mIcons, "ui-prev", IconButton::Look::Boxed);
        previous->Size(32, 32).IconSize(14).Disabled(!canStep);
        previous->onClick = [step] { step(-1); };
        auto next = std::make_shared<IconButton>(mTheme, mIcons, "ui-next", IconButton::Look::Boxed);
        next->Size(32, 32).IconSize(14).Disabled(!canStep);
        next->onClick = [step] { step(1); };
        auto file = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        file->Size(64, 30).Label("File\xE2\x80\xA6", 11.0f);
        file->onClick = [this, b, &commands] {
            commands.BrowseNodeResource(b->nodeId, b->resourceType, b->index,
                                        b->resourceType == "ir" ? (b->role.gear == "space" ? "reverb" : "cab")
                                                                : (b->role.gear.empty() ? "Local" : b->role.gear));
            b->previewed = true; // a file chosen there is the new choice; Cancel puts back the old
            b->fillFooter();     // which OK keeps
        };
        std::vector<Ptr> tools{favourites, HGap(6), Middle(group), HGap(6), Middle(previous), HGap(4), Middle(next)};
        // All | Favourites is about 130 wide; then the three square buttons and their gaps.
        float toolsWidth = 130.0f + 6.0f + 32.0f + 6.0f + 32.0f + 4.0f + 32.0f;

        if (!b->onPick)
        {
            tools.insert(tools.end(), {HGap(6), file});
            toolsWidth += 70.0f;
        }

        auto searchBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
        searchBtn->Size(68, 30).Label("Search", 11.0f);
        searchBtn->onClick = [b] {
            if (b->fillList)
            {
                b->fillList();
            }
        };

        // The search keeps at least 220 px. Where that and everything else do not fit across the
        // dialog (800 wide squeezed it to "Searc"), the search and the tools take the first row
        // and the filters a second.
        const float inner = std::min(944.0f, ViewSize().x - 16.0f) - 32.0f;
        b->controlsTwoRows = 220.0f + 6.0f + 68.0f + 8.0f + filtersWidth + 6.0f + toolsWidth > inner;

        const auto withTags = [&tagBar](Ptr controls) {
            return tagBar ? Col({controls, VGap(6), FixedHeight(28, tagBar)}) : controls;
        };

        if (b->controlsTwoRows)
        {
            std::vector<Ptr> first{WidthRange(160.0f, el::full_extent, b->searchElement), HGap(6), Middle(searchBtn),
                                   HGap(8)};
            first.insert(first.end(), tools.begin(), tools.end());
            row.push_back(Stretch());
            return withTags(Col({FixedHeight(34, Row(first)), VGap(6), FixedHeight(30, Row(row))}));
        }

        std::vector<Ptr> one{WidthRange(220.0f, el::full_extent, b->searchElement), HGap(6), Middle(searchBtn),
                             HGap(8)};
        one.insert(one.end(), row.begin(), row.end());
        one.push_back(HGap(6));
        one.insert(one.end(), tools.begin(), tools.end());
        return withTags(FixedHeight(34, Row(one)));
    };

    // ── Folder ──────────────────────────────────────────────────────────────────
    const auto roots = [this]() {
        std::vector<std::tuple<std::string, std::string, std::string>> list; // id, label, path

        if (const auto it = mState.appSettings.find(kRootsSetting); it != mState.appSettings.end() && it->is_array())
        {
            for (const auto& r : *it)
            {
                if (r.is_object())
                {
                    list.emplace_back(r.value("id", ""), r.value("label", ""), r.value("path", ""));
                }
            }
        }

        return list;
    };
    const auto defaultLocationForRole = [this, b, roots]() -> std::optional<std::pair<std::string, std::string>> {
        const auto defaults = mState.appSettings.find(kDefaultLocationsSetting);

        if (defaults == mState.appSettings.end() || !defaults->is_object())
        {
            return std::nullopt;
        }

        const auto roleKey = RoleContextKey(b->role.context);

        if (!defaults->contains(roleKey) || !(*defaults)[roleKey].is_object())
        {
            return std::nullopt;
        }

        const auto& entry = (*defaults)[roleKey];
        const auto defRootId = entry.value("rootId", std::string());
        const auto defPath = entry.value("path", std::string());

        for (const auto& [id, name, rootPath] : roots())
        {
            if (id == defRootId)
            {
                return std::make_pair(id, IsPathWithinRoot(defPath, rootPath) ? defPath : rootPath);
            }
        }

        return std::nullopt;
    };
    const auto rememberLocation = [this, b, memory](const std::string& path) {
        memory->sessionFolderRootId = b->rootId;
        memory->sessionFolderPath = path;

        auto locations = mState.appSettings.value(kLastLocationsSetting, nlohmann::json::object());

        if (!locations.is_object())
        {
            locations = nlohmann::json::object();
        }

        locations[b->role.context] = {{"rootId", b->rootId}, {"path", path}};
        mSession.Commands().SetSetting(kLastLocationsSetting, locations);
    };
    const auto saveCurrentFolderScroll = [this, b, memory]() {
        if (!mState.resourceFolder.path.empty())
        {
            if (const auto old = b->folderRows.lock())
            {
                memory->folderScrollPositions[ComparablePath(mState.resourceFolder.path)] = old->Scrolled();
            }
        }
    };
    const auto openFolder = [this, b, rememberLocation, saveCurrentFolderScroll](const std::string& path,
                                                                                 bool restoreScroll = false) {
        saveCurrentFolderScroll();
        b->pendingRestoreScroll = restoreScroll;
        mSession.Commands().ListResourceFolder(path);
        rememberLocation(path);
    };

    // A folder file's library entry: the one the listing names, else one with the same path
    // (folderFileLibraryMatch), so a file saved since the listing reads as in the library.
    const auto entryFor = [this](const ResourceFolderListing::File& file) -> const LibraryResource* {
        if (file.inLibrary && !file.libraryId.empty())
        {
            if (const auto* r = mState.FindLibraryResource(file.resourceType, file.libraryId))
            {
                return r;
            }
        }

        const auto path = ComparablePath(file.path);

        if (const auto it = mState.resources.find(file.resourceType); it != mState.resources.end())
        {
            for (const auto& r : it->second)
            {
                if (!r.filePath.empty() && ComparablePath(r.filePath) == path)
                {
                    return &r;
                }
            }
        }

        return nullptr;
    };
    // Into the library where it is (buildFolderImportPayload): the slot's category, its tags and
    // what a lookup found, unless an edit says otherwise; with a node, loaded into its slot too.
    // slotImportCategory: an IR slot's cab or reverb, a model slot's gear, else the folder's name.
    const auto folderImportCategory = [this, b] {
        if (b->resourceType == "ir")
        {
            return std::string(b->role.gear == "space" ? "reverb" : "cab");
        }

        // "full-rig" is only a browse hint when a preset has no cab IR yet: do not stamp it
        // onto a local capture that did not declare itself a full rig.
        if (!b->role.gear.empty() && b->role.gear != "full-rig")
        {
            return b->role.gear;
        }

        return mState.resourceFolder.name.empty() ? std::string("Folder") : mState.resourceFolder.name;
    };
    const auto saveFolderFile = [this, weak = std::weak_ptr<Browser>(state), roots, folderImportCategory](
                                    const ResourceFolderListing::File& file, const std::optional<std::string>& name,
                                    const std::optional<std::string>& category,
                                    const std::optional<std::vector<std::string>>& tags, bool load) {
        const auto st = weak.lock();

        if (!st)
        {
            return;
        }

        const auto slotCategory = folderImportCategory();
        std::string sourceFolder = mState.resourceFolder.path;

        for (const auto& [id, label, path] : roots())
        {
            if (id == st->rootId && !path.empty())
            {
                sourceFolder = path;
            }
        }

        const auto saved = BuildFolderImport(file, mSession.FolderLookup().DetailsFor(file), slotCategory, sourceFolder,
                                             name, category, tags);
        mSession.Commands().SaveLocalLibraryResource(file.resourceType, file.path, saved.name, saved.metadata,
                                                     load ? st->nodeId : std::string(), load ? st->index : -1,
                                                     saved.category, saved.tags);
    };
    const auto folderList = [this, b, memory, preview, refillList, openFolder, entryFor, saveFolderFile]() -> Ptr {
        const auto& listing = mState.resourceFolder;
        // Made as they scroll into view (the web UI's virtualList.ts): each row's height and maker.
        std::vector<VirtualRow> rows;

        if (b->rootId.empty())
        {
            auto hint = std::make_shared<Text>(mTheme, "Add a folder of models or IRs to browse it here.", 12.0f);
            hint->Colour(mTheme.TextMuted()).Alignment(Text::Align::Centre);
            return FixedHeight(60, hint);
        }

        if (!listing.error.empty())
        {
            auto error = std::make_shared<Text>(mTheme, listing.error, 12.0f);
            error->Colour(mTheme.Error()).Alignment(Text::Align::Centre);
            return FixedHeight(60, error);
        }

        const auto filter = Lower(b->filter);
        std::vector<std::string> inLibrary; // the files' library ids, for their tone pictures

        const auto parentNorm = ComparablePath(listing.path);
        const auto lastVisitedIt = memory->lastVisitedChildByParent.find(parentNorm);
        const std::string lastVisitedChild =
            lastVisitedIt != memory->lastVisitedChildByParent.end() ? lastVisitedIt->second : std::string();

        const bool indexedMode = b->folderScope != "folder";

        if (!indexedMode)
        {
            for (const auto& dir : listing.dirs)
            {
                if (!filter.empty() && Lower(dir.name).find(filter) == std::string::npos)
                {
                    continue;
                }

                const bool wasLastVisited = !lastVisitedChild.empty() && ComparablePath(dir.path) == lastVisitedChild;
                rows.push_back(
                    {kFolderRowHeight,
                     [this, openFolder, memory, parentNorm, name = dir.name, path = dir.path, wasLastVisited]() -> Ptr {
                         auto row = std::make_shared<BrowserRow>(mTheme, mIcons, name, "");
                         row->icon = "ui-folder";
                         row->selected = wasLastVisited;
                         row->onClick = [openFolder, memory, parentNorm, path] {
                             memory->lastVisitedChildByParent[parentNorm] = ComparablePath(path);
                             openFolder(path, false);
                         };
                         return row;
                     }});
            }
        }

        // Files known to come from the same tone (a lookup's, or their library entries') are one
        // group, as the web UI's folderGroups.ts draws them.
        auto& lookup = mSession.FolderLookup();
        std::vector<const ResourceFolderListing::File*> shown;
        b->listedFiles.clear();

        const auto& sourceFiles = indexedMode ? mState.localIndexResults.files : listing.files;

        for (const auto& file : sourceFiles)
        {
            if (indexedMode && file.resourceType != b->resourceType)
            {
                continue;
            }

            if (!indexedMode && !filter.empty())
            {
                std::string hay = file.name + " " + file.displayName + " " + file.category;

                for (const auto& t : FolderFileTags(file, entryFor(file)))
                {
                    hay += " " + t;
                }

                if (file.metadata.is_object())
                {
                    for (const char* k :
                         {"namName", "gearMake", "gearModel", "toneType", "creatorName", "authorUsername"})
                    {
                        if (file.metadata.contains(k) && file.metadata[k].is_string())
                        {
                            hay += " " + file.metadata[k].get<std::string>();
                        }
                    }
                }

                if (Lower(hay).find(filter) == std::string::npos)
                {
                    continue;
                }
            }

            shown.push_back(&file);

            if (file.resourceType == b->resourceType)
            {
                b->listedFiles.push_back(file);
            }
        }

        std::stable_sort(shown.begin(), shown.end(),
                         [b, entryFor](const ResourceFolderListing::File* a, const ResourceFolderListing::File* c) {
                             if (b->folderSort == "modified")
                             {
                                 if (a->mtimeNs != c->mtimeNs)
                                 {
                                     return a->mtimeNs > c->mtimeNs;
                                 }
                             }
                             else if (b->folderSort == "size")
                             {
                                 if (a->sizeBytes != c->sizeBytes)
                                 {
                                     return a->sizeBytes > c->sizeBytes;
                                 }
                             }
                             else if (b->folderSort == "library")
                             {
                                 const bool al = entryFor(*a) != nullptr || a->inLibrary;
                                 const bool cl = entryFor(*c) != nullptr || c->inLibrary;

                                 if (al != cl)
                                 {
                                     return al;
                                 }
                             }

                             const auto na = Lower(a->displayName.empty() ? a->name : a->displayName);
                             const auto nc = Lower(c->displayName.empty() ? c->name : c->displayName);
                             return na < nc;
                         });

        const auto https = [](const std::string& url) { return url.rfind("https://", 0) == 0 ? url : std::string(); };
        const auto libraryIdOf = [b, entryFor](const ResourceFolderListing::File& file) {
            const auto* entry = file.resourceType == b->resourceType ? entryFor(file) : nullptr;
            return entry != nullptr ? entry->id : std::string();
        };
        const float listWidth = std::min(944.0f, ViewSize().x - 16.0f) - 32.0f - 10.0f;

        // What a row's menu changed (an entry edited or removed, a file added) is listed again.
        const auto relist = [this, weak = b->self, refillList] {
            const auto st = weak.lock();

            if (!st)
            {
                return;
            }

            if (st->folderScope != "folder")
            {
                mSession.Commands().QueryLocalIndex({
                    {"requestId", std::to_string(++st->folderQuerySeq)},
                    {"scope", st->folderScope},
                    {"folderPath", mState.resourceFolder.path},
                    {"query", st->filter},
                    {"resourceType", st->resourceType},
                    {"limit", 400},
                });
            }
            else if (!mState.resourceFolder.path.empty())
            {
                mSession.Commands().ListResourceFolder(mState.resourceFolder.path);
            }

            refillList();
        };
        // A file's row: the same row the Library tab and the Models & IRs page list (pick mode).
        // One of the other type is listed, dimmed, and cannot be chosen.
        auto* folderLookup = &lookup;
        const auto fileRow = [this, b, preview, refillList, relist, entryFor, saveFolderFile, folderLookup, https,
                              libraryIdOf, listWidth](const ResourceFolderListing::File& file, bool member) -> Ptr {
            const bool wanted = file.resourceType == b->resourceType;
            const auto* details = folderLookup->DetailsFor(file);
            RowSpec spec;
            spec.type = file.resourceType;
            spec.entry = entryFor(file);
            spec.file = &file;
            spec.toneDetails = details;
            spec.pick = true;
            spec.selected = wanted && !b->selectedPath.empty() && b->selectedPath == file.path;
            spec.groupMember = member;

            // A file in the library shows its entry's tone picture, as the Library tab does; else
            // the picture of the tone a lookup matched it to, or its own metadata names (https only).
            auto remotePicture = details != nullptr ? https(MetaText(*details, "imageUrl")) : std::string();
            remotePicture = remotePicture.empty() ? https(MetaText(file.metadata, "imageUrl")) : remotePicture;

            if (const auto libraryId = libraryIdOf(file); !libraryId.empty() || !remotePicture.empty())
            {
                spec.picture = [this, b, libraryId, remotePicture]() -> std::shared_ptr<artist::image> {
                    auto image = !libraryId.empty() && b->thumbnailFor ? b->thumbnailFor(libraryId) : nullptr;
                    return image || remotePicture.empty() ? image : RemoteImage(remotePicture);
                };
            }

            if (wanted)
            {
                spec.onClick = [preview, refillList, path = file.path] {
                    preview({}, path);
                    refillList();
                };
                spec.onListen = spec.onClick;
                spec.onConfirm = [this, preview, path = file.path] {
                    preview({}, path);
                    CloseOverlay();
                };
            }

            spec.onDetails = [b, refillList, path = file.path] {
                b->expandedPath = b->expandedPath == path ? std::string() : path;
                refillList();
            };
            // Added from a slot's dialog it is filed under what the slot takes.
            spec.onAdd = [saveFolderFile, refillList, file](bool) {
                saveFolderFile(file, std::nullopt, std::nullopt, std::nullopt, false);
                refillList();
            };
            spec.onChanged = relist;
            auto row = MakeResourceRow(spec);
            row->dimmed = row->dimmed || !wanted;

            if (b->expandedPath != file.path)
            {
                return row;
            }

            DetailsHooks hooks;
            hooks.redraw = refillList;
            return Col({row, FolderFileDetailsPanel(file, details, listWidth, hooks)});
        };
        // A file's row, its picture asked for; one showing its details is measured once made.
        const auto makeFile = std::make_shared<decltype(fileRow)>(fileRow); // one for all the rows
        const auto addFile = [&rows, &inLibrary, b, makeFile, libraryIdOf](const ResourceFolderListing::File& file,
                                                                           bool member) {
            if (const auto libraryId = libraryIdOf(file); !libraryId.empty())
            {
                inLibrary.push_back(libraryId);
            }

            rows.push_back({b->expandedPath == file.path ? -1.0f : kFileRowHeight,
                            [makeFile, file, member] { return (*makeFile)(file, member); }});
        };

        const auto grouped =
            GroupFolderFiles(shown, [&lookup](const ResourceFolderListing::File& f) { return lookup.DetailsFor(f); });

        for (const auto& item : grouped.items)
        {
            if (item.file != nullptr)
            {
                addFile(*item.file, false);
                continue;
            }

            const auto& group = grouped.groups[item.group];
            const bool holdsSelected =
                !b->selectedPath.empty() &&
                std::any_of(group.files.begin(), group.files.end(),
                            [b](const ResourceFolderListing::File* f) { return f->path == b->selectedPath; });
            const auto toggled = b->openPacks.find(group.key);
            const bool open = toggled != b->openPacks.end() ? toggled->second : (holdsSelected || !b->filter.empty());

            // The tone's title, else what its models' library names share, else its gear, else the
            // first file's name; "gear · by creator · N models"; a member's picture, else the tone's.
            std::vector<std::string> names, memberIds;

            for (const auto* f : group.files)
            {
                const auto id = libraryIdOf(*f);
                const auto* entry = id.empty() ? nullptr : mState.FindLibraryResource(f->resourceType, id);
                names.push_back(entry != nullptr ? entry->name : std::string());

                if (!id.empty())
                {
                    memberIds.push_back(id);
                }
            }

            auto title = group.title.empty() ? SharedTonePrefix(names) : group.title;
            const auto gearMake = MetaText(group.metadata, "gearMake");
            const auto gearModel = MetaText(group.metadata, "gearModel");
            const auto gear = !gearModel.empty() && Lower(gearModel).rfind(Lower(gearMake), 0) == 0
                                  ? gearModel
                                  : gearMake + (gearMake.empty() || gearModel.empty() ? "" : " ") + gearModel;
            title = title.empty() ? gear : title;
            title = title.empty() ? group.files.front()->name : title;

            auto category = MetaText(group.metadata, "tone3000Category");
            category = category.empty() ? MetaText(group.metadata, "gear") : category;
            const auto line = GroupMetaLine({FolderGroupCreator(group.metadata)}, group.files.size(), b->resourceType);
            rows.push_back({kFileRowHeight,
                            [this, b, refillList, title, open, memberIds, key = group.key,
                             detail = category.empty() ? line : category + " \xC2\xB7 " + line,
                             tonePicture = https(MetaText(group.metadata, "imageUrl"))]() -> Ptr {
                                auto head = std::make_shared<BrowserRow>(mTheme, mIcons, title, detail);
                                head->note = open ? "\xE2\x96\xB4" : "\xE2\x96\xBE";
                                head->pictureSlot = true;
                                head->picture = [this, b, memberIds, tonePicture]() -> std::shared_ptr<artist::image> {
                                    for (const auto& id : memberIds)
                                    {
                                        if (auto image = b->thumbnailFor ? b->thumbnailFor(id) : nullptr)
                                        {
                                            return image;
                                        }
                                    }

                                    return tonePicture.empty() ? nullptr : RemoteImage(tonePicture);
                                };
                                head->onClick = [b, refillList, key, open] {
                                    b->openPacks[key] = !open;
                                    refillList();
                                };
                                return head;
                            }});

            if (open)
            {
                for (const auto* f : group.files)
                {
                    addFile(*f, true);
                }
            }
        }

        if (b->thumbnails)
        {
            b->thumbnails->Request(b->resourceType, inLibrary);
        }

        if (b->updateLookupButton)
        {
            b->updateLookupButton();
        }

        if (rows.empty())
        {
            b->folderRows.reset();
            auto none = std::make_shared<Text>(
                mTheme, listing.path.empty() ? "Loading\xE2\x80\xA6" : "No models or IRs here.", 12.0f);
            none->Colour(mTheme.TextMuted()).Alignment(Text::Align::Centre);
            return FixedHeight(60, none);
        }

        // The rows' gap (.resource-browser-list's), under each but the last.
        for (std::size_t i = 0; i + 1 < rows.size(); ++i)
        {
            auto& row = rows[i];
            row.height = row.height < 0.0f ? row.height : row.height + kFolderRowGap;
            row.make = [make = std::move(row.make)] { return Pad(0, 0, 0, kFolderRowGap, make()); };
        }

        // A rebuild (a click, a lookup's answer) keeps the place; returning via Up or reopening
        // restores the saved scroll offset for this folder; entering a new subfolder starts at top.
        auto list = std::make_shared<VirtualList>(std::make_shared<VirtualRows>(std::move(rows)), kFolderOverscan);
        const auto key = listing.path + "\n" + b->filter;

        if (const auto old = b->folderRows.lock(); old && b->folderRowsKey == key)
        {
            list->StartAt(old->Scrolled());
        }
        else if (b->pendingRestoreScroll && b->filter.empty())
        {
            if (const auto it = memory->folderScrollPositions.find(ComparablePath(listing.path));
                it != memory->folderScrollPositions.end() && it->second > 0.0f)
            {
                list->StartAt(it->second);
            }

            b->pendingRestoreScroll = false;
        }
        else
        {
            b->pendingRestoreScroll = false;
        }

        b->folderRows = list;
        b->folderRowsKey = key;
        return list;
    };

    const auto folderControls = [this, b, memory, roots, defaultLocationForRole, openFolder, refillList]() -> Ptr {
        const auto list = roots();
        const auto defaultLoc = defaultLocationForRole();
        std::string label = "Choose a folder";

        for (const auto& [id, name, path] : list)
        {
            if (id == b->rootId)
            {
                label = name.empty() ? path : name;

                if (defaultLoc && defaultLoc->first == id)
                {
                    label += " (Default)";
                }
            }
        }

        auto rootButton = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        rootButton->Size(140, 30).Label(label, 11.0f).Caret(true).Disabled(list.empty());
        rootButton->onClick = [this, b, list, defaultLoc, openFolder, r = rootButton.get()] {
            std::vector<MenuItem> items;

            for (const auto& [id, name, path] : list)
            {
                auto itemLabel = name.empty() ? path : name;

                if (defaultLoc && defaultLoc->first == id)
                {
                    itemLabel += " (Default)";
                }

                items.push_back({itemLabel, id == b->rootId, false, [this, b, id = id, path = path, openFolder] {
                                     b->rootId = id;
                                     mSession.Commands().SetSetting(kActiveRootSetting, id);
                                     b->fillControls();
                                     openFolder(path, false);
                                 }});
            }

            OpenDropdown(r->Bounds(), std::move(items), 220.0f);
        };
        auto remove = std::make_shared<IconButton>(mTheme, mIcons, "ui-trash", IconButton::Look::Boxed);
        remove->Size(30, 30).IconSize(14).Disabled(b->rootId.empty());
        remove->Tooltip("Remove from list\xE2\x80\xA6");
        std::string removeLabel;

        for (const auto& [id, name, path] : list)
        {
            if (id == b->rootId)
            {
                removeLabel = name.empty() ? path : name;
            }
        }

        const auto removeRoot = [this, b, memory] {
            const auto removedId = b->rootId;
            auto rootsJson = mState.appSettings.value(kRootsSetting, nlohmann::json::array());
            nlohmann::json kept = nlohmann::json::array();

            for (const auto& r : rootsJson)
            {
                if (r.is_object() && r.value("id", "") != removedId)
                {
                    kept.push_back(r);
                }
            }

            mSession.Commands().SetSetting(kRootsSetting, kept);

            const auto pruneByRoot = [this, &removedId](const char* key) {
                auto mapJson = mState.appSettings.value(key, nlohmann::json::object());

                if (!mapJson.is_object())
                {
                    return;
                }

                nlohmann::json pruned = nlohmann::json::object();
                bool changed = false;

                for (const auto& [k, v] : mapJson.items())
                {
                    if (v.is_object() && v.value("rootId", "") == removedId)
                    {
                        changed = true;
                        continue;
                    }

                    pruned[k] = v;
                }

                if (changed)
                {
                    mSession.Commands().SetSetting(key, pruned);
                }
            };
            pruneByRoot(kLastLocationsSetting);
            pruneByRoot(kDefaultLocationsSetting);

            if (memory->sessionFolderRootId == removedId)
            {
                memory->sessionFolderRootId.clear();
                memory->sessionFolderPath.clear();
            }

            b->rootId.clear();
            // Refilled once this click is over: the button is in what the refill replaces.
            mSession.View().post([weak = b->self] {
                if (const auto st = weak.lock(); st && st->fillControls)
                {
                    st->fillControls();
                    st->fillList();
                }
            });
        };
        // Asked first, over the dialog (a confirm of its own would take the dialog's place).
        remove->onClick = [this, removeRoot, removeLabel, at = remove.get()] {
            OpenDropdown(at->Bounds(),
                         {{"Remove \"" + removeLabel + "\" from your folders?", false, true, {}},
                          {"Its files stay on disk, and anything added to your library stays in it.",
                           false,
                           false,
                           {},
                           {},
                           {},
                           0,
                           {},
                           false,
                           true},
                          {"Remove", false, false, removeRoot},
                          {"Cancel", false, false, [] {}}},
                         320.0f);
        };
        auto add = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        add->Size(100, 30).Label("Add folder\xE2\x80\xA6", 11.0f);
        add->onClick = [this] { mSession.Commands().BrowseResourceFolder(); };

        const auto runFolderIndexQuery = [this, b] {
            if (b->folderScope == "folder")
            {
                return;
            }

            mSession.Commands().QueryLocalIndex({
                {"requestId", std::to_string(++b->folderQuerySeq)},
                {"scope", b->folderScope},
                {"folderPath", mState.resourceFolder.path},
                {"query", b->filter},
                {"resourceType", b->resourceType},
                {"limit", 400},
            });
        };

        auto scopeBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        const std::string scopeLabel = b->folderScope == "subfolders"
                                           ? "All subfolders"
                                           : (b->folderScope == "all" ? "All folders" : "This folder");
        scopeBtn->Size(112, 30).Label(scopeLabel, 11.0f).Caret(true);
        scopeBtn->onClick = [this, b, runFolderIndexQuery, refillList, s = scopeBtn.get()] {
            std::vector<MenuItem> items;

            for (const auto& [lbl, val] : {std::pair{"This folder", "folder"},
                                           std::pair{"All subfolders", "subfolders"}, std::pair{"All folders", "all"}})
            {
                const std::string choice(val);
                items.push_back({lbl, b->folderScope == choice, false, [b, runFolderIndexQuery, refillList, choice] {
                                     b->folderScope = choice;

                                     if (b->folderScope != "folder")
                                     {
                                         runFolderIndexQuery();
                                     }

                                     if (b->fillControls)
                                     {
                                         b->fillControls();
                                     }

                                     refillList();
                                 }});
            }

            OpenDropdown(s->Bounds(), std::move(items), 150.0f);
        };

        auto sortBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        const std::string sortLabel = b->folderSort == "modified"  ? "Sort: Modified"
                                      : b->folderSort == "size"    ? "Sort: Size"
                                      : b->folderSort == "library" ? "Sort: In library"
                                                                   : "Sort: Name";
        sortBtn->Size(118, 30).Label(sortLabel, 11.0f).Caret(true);
        sortBtn->onClick = [this, b, refillList, s = sortBtn.get()] {
            std::vector<MenuItem> items;

            for (const auto& [lbl, val] : {std::pair{"Sort: Name", "name"}, std::pair{"Sort: Modified", "modified"},
                                           std::pair{"Sort: Size", "size"}, std::pair{"Sort: In library", "library"}})
            {
                const std::string choice(val);
                items.push_back({lbl, b->folderSort == choice, false, [b, refillList, choice] {
                                     b->folderSort = choice;

                                     if (b->fillControls)
                                     {
                                         b->fillControls();
                                     }

                                     refillList();
                                 }});
            }

            OpenDropdown(s->Bounds(), std::move(items), 150.0f);
        };

        if (!b->filterBox)
        {
            auto [element, box] = el::input_box("Search files, gear, tags\xE2\x80\xA6", Font(Weight::Regular), 1.0f);
            b->filterBox = box;
            b->filterElement = el::share(std::move(element));
            b->filterBox->on_text = [b, runFolderIndexQuery](std::string_view text) {
                b->filter = std::string(text);

                if (b->folderScope != "folder")
                {
                    runFolderIndexQuery();
                }

                if (b->fillList)
                {
                    b->fillList();
                }
            };
            b->filterBox->on_enter = [b, runFolderIndexQuery](std::string_view text) {
                b->filter = std::string(text);

                if (b->folderScope != "folder")
                {
                    runFolderIndexQuery();
                }

                if (b->fillList)
                {
                    b->fillList();
                }

                return true;
            };
        }

        // Where the listing is, with the way up and per-role default controls.
        const auto& listing = mState.resourceFolder;
        auto up = std::make_shared<IconButton>(mTheme, mIcons, "ui-up", IconButton::Look::Boxed);
        up->Size(30, 30).IconSize(14).Disabled(listing.parent.empty() || b->rootId.empty());
        up->onClick = [openFolder, memory, parent = listing.parent, current = listing.path] {
            if (!parent.empty() && !current.empty())
            {
                memory->lastVisitedChildByParent[ComparablePath(parent)] = ComparablePath(current);
            }

            openFolder(parent, true);
        };

        const auto roleKey = RoleContextKey(b->role.context);
        const auto roleLabel = RoleLabel(b->role.context);
        const bool isCurrentDefault =
            defaultLoc && !listing.path.empty() && ComparablePath(defaultLoc->second) == ComparablePath(listing.path);

        auto setDefault = std::make_shared<IconButton>(mTheme, mIcons, isCurrentDefault ? "ui-star-filled" : "ui-star",
                                                       IconButton::Look::Boxed);
        setDefault->Size(30, 30).IconSize(14).Lit(isCurrentDefault).Disabled(b->rootId.empty() || listing.path.empty());
        setDefault->Tooltip(isCurrentDefault ? "Default folder for " + roleLabel + " (click to clear)"
                                             : "Set as default folder for " + roleLabel);
        setDefault->onClick = [this, b, roleKey, isCurrentDefault, rootId = b->rootId, path = listing.path] {
            auto defaults = mState.appSettings.value(kDefaultLocationsSetting, nlohmann::json::object());

            if (!defaults.is_object())
            {
                defaults = nlohmann::json::object();
            }

            if (isCurrentDefault)
            {
                defaults.erase(roleKey);
            }
            else
            {
                defaults[roleKey] = {{"rootId", rootId}, {"path", path}};
            }

            mSession.Commands().SetSetting(kDefaultLocationsSetting, defaults);
            mSession.View().post([weak = b->self] {
                if (const auto st = weak.lock(); st && st->fillControls)
                {
                    st->fillControls();
                }
            });
        };

        std::vector<Ptr> second{up};

        if (defaultLoc && !isCurrentDefault)
        {
            auto goDefault = std::make_shared<IconButton>(mTheme, mIcons, "ui-home", IconButton::Look::Boxed);
            goDefault->Size(30, 30).IconSize(14);
            goDefault->Tooltip("Go to default folder for " + roleLabel + " (" + defaultLoc->second + ")");
            goDefault->onClick = [this, b, openFolder, defRootId = defaultLoc->first, defPath = defaultLoc->second] {
                if (b->rootId != defRootId)
                {
                    b->rootId = defRootId;
                    mSession.Commands().SetSetting(kActiveRootSetting, defRootId);
                }

                b->fillControls();
                openFolder(defPath, false);
            };
            second.push_back(HGap(4));
            second.push_back(goDefault);
        }

        second.push_back(HGap(4));
        second.push_back(setDefault);

        auto where =
            std::make_shared<Text>(mTheme, b->rootId.empty() ? std::string() : listing.path, 11.0f, Weight::Medium);
        where->Colour(mTheme.TextSecondary());
        std::size_t files = 0;

        for (const auto& f : listing.files)
        {
            files += f.resourceType == b->resourceType ? 1 : 0;
        }

        auto counts =
            std::make_shared<Text>(mTheme,
                                   b->rootId.empty() ? std::string()
                                                     : std::to_string(listing.dirs.size()) +
                                                           (listing.dirs.size() == 1 ? " folder  " : " folders  ") +
                                                           std::to_string(files) + (files == 1 ? " file" : " files"),
                                   10.5f);
        counts->Colour(mTheme.TextMuted()).Fixed(true);
        second.push_back(HGap(10));
        second.push_back(where);
        second.push_back(HGap(10));
        second.push_back(counts);

        // "Identify on Tone3000" goes to Tone3000 (through Soundshed's relay), so only with that on.
        b->lookupButton.reset();

        if (IsFeatureEnabled(mState, Feature::Tone3000) && !b->rootId.empty())
        {
            auto lookUp = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            lookUp->Size(150, 30).Label("Identify on Tone3000", 11.0f);
            lookUp->onClick = [this, b, refillList, alive = std::weak_ptr<bool>(mAlive)] {
                auto& folderLookup = mSession.FolderLookup();

                if (folderLookup.Running())
                {
                    return;
                }

                // Each file done regroups the list (a match joins its tone's group); the label counts.
                const auto changed = [weak = b->self, refillList, alive] {
                    if (const auto st = weak.lock(); st && alive.lock())
                    {
                        refillList();

                        if (st->updateLookupButton)
                        {
                            st->updateLookupButton();
                        }
                    }
                };
                folderLookup.Start(
                    b->listedFiles, changed, [this, changed, alive](const FolderToneLookup::Summary& summary) {
                        if (!alive.lock())
                        {
                            return;
                        }

                        changed();

                        if (!summary.error.empty())
                        {
                            ShowToast("Could not identify them", summary.error, true);
                            return;
                        }

                        if (summary.looked == 0)
                        {
                            return;
                        }

                        // Said as the Models & IRs page says it.
                        ShowToast(summary.found > 0 ? "Identified " + std::to_string(summary.found) + " of " +
                                                          std::to_string(summary.looked)
                                                    : "None of " + std::to_string(summary.looked) + " is on Tone3000",
                                  summary.remaining > 0 ? std::to_string(summary.remaining) + " still to look up."
                                                        : std::string(),
                                  false);
                    });
            };
            b->lookupButton = lookUp;
            second.push_back(HGap(10));
            second.push_back(lookUp);
        }

        return Col({FixedHeight(30, Row({rootButton, HGap(6), remove, HGap(6), add, HGap(6), scopeBtn, HGap(6), sortBtn,
                                         HGap(8), b->filterElement})),
                    VGap(8), FixedHeight(30, Row(second))});
    };
    // The button's label and state: what it would do, or how far a lookup has got.
    b->updateLookupButton = [this, b] {
        if (!b->lookupButton)
        {
            return;
        }

        const auto& folderLookup = mSession.FolderLookup();
        const auto pending = std::count_if(
            b->listedFiles.begin(), b->listedFiles.end(),
            [&folderLookup](const ResourceFolderListing::File& f) { return folderLookup.NeedsLookup(f); });

        if (folderLookup.Running())
        {
            const auto total = folderLookup.Total();
            const auto at = std::min(folderLookup.Done() + 1, total);
            b->lookupButton
                ->Label("Identifying " + std::to_string(at) + " of " + std::to_string(total) + "\xE2\x80\xA6", 11.0f)
                .Disabled(true);
        }
        else
        {
            b->lookupButton->Label("Identify on Tone3000", 11.0f).Disabled(pending == 0);
        }

        mSession.View().refresh();
    };

    // ── Tone 3000 ───────────────────────────────────────────────────────────────
    // Favourites are the player's own (tones/favorited), unlocked when signed in with Tone3000.
    const auto canListFavourites = [this] { return mSession.Tones().Tone3000SignedIn(); };
    const auto search = [this, b, memory, canListFavourites](int page, bool forceRefresh) {
        const int sequence = ++b->t3Sequence;
        b->t3Error.clear();
        b->t3Page = std::max(1, page);
        b->t3Open.clear();
        b->t3Tones.clear();

        if (forceRefresh)
        {
            memory->t3ModelsByTone.clear();
            ++b->t3ModelsGeneration;
        }

        // Without a way in, the list says so (its message) and nothing is asked.
        if ((b->t3Favourites && !canListFavourites()) || mSession.Tones().Tone3000NeedsKey())
        {
            b->t3Loading = false;
            b->t3Pages = 1;
            b->t3FetchedAt.reset();
            b->fillList();

            if (b->fillFooter)
            {
                b->fillFooter();
            }

            return;
        }

        const std::string arch = b->resourceType == "nam" ? b->t3Arch : std::string();

        if (mResourceBrowserT3FavInvalidation != mSession.Tones().Tone3000FavoritesInvalidationVersion())
        {
            mResourceBrowserT3FavInvalidation = mSession.Tones().Tone3000FavoritesInvalidationVersion();
            mResourceBrowserT3Cache.ClearFavourites();
        }

        if (!b->t3Favourites && mSession.Tones().Tone3000SignedIn())
        {
            mSession.Tones().EnsureTone3000FavoritesLoaded(forceRefresh);
        }

        guitarfx::uiclient::Tone3000ResultsRequest cacheReq;
        cacheReq.favourites = b->t3Favourites;
        cacheReq.categoryId = b->resourceType + ":" + b->t3Gear;
        cacheReq.query = b->t3Favourites ? std::string() : b->t3Query;
        cacheReq.sort = b->t3Sort;
        cacheReq.page = b->t3Page;
        cacheReq.architecture = arch;

        if (!forceRefresh)
        {
            if (const auto cached = mResourceBrowserT3Cache.Find(cacheReq, std::chrono::system_clock::now()))
            {
                b->t3Loading = false;
                b->t3Tones = cached->tones;
                b->t3Page = cached->page;
                b->t3Pages = cached->totalPages;
                b->t3FetchedAt = cached->fetchedAt;

                if (b->fillList)
                {
                    b->fillList();
                }

                if (b->fillFooter)
                {
                    b->fillFooter();
                }

                return;
            }
        }

        const auto done = [this, b, sequence, cacheReq](const t3::Page<t3::Tone>& result, const std::string& error) {
            if (sequence != b->t3Sequence)
            {
                return;
            }

            b->t3Loading = false;
            b->t3Error = error;
            b->t3Tones = result.items;
            b->t3Pages = result.totalPages;

            if (error.empty())
            {
                const auto fetchedAt = std::chrono::system_clock::now();
                b->t3FetchedAt = fetchedAt;
                guitarfx::uiclient::Tone3000CachedResults entry;
                entry.request = cacheReq;
                entry.tones = result.items;
                entry.page = b->t3Page;
                entry.totalPages = std::max(1, result.totalPages);
                entry.fetchedAt = fetchedAt;
                mResourceBrowserT3Cache.Store(std::move(entry));
            }
            else
            {
                b->t3FetchedAt.reset();
            }

            if (b->fillList)
            {
                b->fillList();
            }

            if (b->fillFooter)
            {
                b->fillFooter();
            }
        };

        b->t3Loading = true;
        b->fillList();

        if (b->fillFooter)
        {
            b->fillFooter(); // the old pages go while the new ones load
        }

        if (b->t3Favourites)
        {
            mSession.Tones().Tone3000Favourites(b->t3Page, done);
            return;
        }

        mSession.Tones().SearchTone3000(b->t3Query, b->t3Gear, b->t3Sort, arch, b->t3Page, done);
    };

    b->searchTone3000 = search;

    const auto makeAudioHost = [this, b]() -> Tone3000AudioPanelHost {
        const float listWidth = std::min(944.0f, ViewSize().x - 16.0f) - 32.0f;
        return Tone3000AudioPanelHost{
            mTheme,
            mIcons,
            mSession,
            mAlive,
            listWidth,
            [this](std::function<void(const std::filesystem::path&)> onPicked) {
                FileDialogRequest req;
                req.save = false;
                req.type = guitarfx::BrowseFileType::AudioFile;
                req.title = "Choose Audio File";
                req.done = [onPicked = std::move(onPicked)](const guitarfx::BrowseFileResult& res) {
                    if (res.success && !res.path.empty() && onPicked)
                    {
                        onPicked(res.path);
                    }
                };
                OpenFilePicker(std::move(req));
            },
            [this](el::rect anchor, std::vector<MenuItem> items, float width) {
                OpenDropdown(anchor, std::move(items), width);
            },
            [weak = b->self] {
                if (const auto st = weak.lock(); st && st->open)
                {
                    if (st->t3AudioMode)
                    {
                        st->t3Tones.clear();

                        for (const auto& match : st->t3Audio->results)
                        {
                            st->t3Tones.push_back(match.tone);
                        }
                    }

                    if (st->fillControls)
                    {
                        st->fillControls();
                    }

                    if (st->fillList)
                    {
                        st->fillList();
                    }

                    if (st->fillFooter)
                    {
                        st->fillFooter();
                    }
                }
            },
        };
    };

    const auto startSimilarFromModel = [this, b, makeAudioHost](const t3::Tone& tone, const t3::Model& model) {
        if (b->resourceType != "nam")
        {
            return;
        }

        b->t3AudioMode = true;
        b->t3Favourites = false;
        b->t3Open.clear();
        b->t3Tones.clear();
        auto host = makeAudioHost();
        StartTone3000SimilarModelSearch(b->t3Audio, host, tone, model);
    };

    const auto tone3000List = [this, b, memory, preview, refillList, canListFavourites,
                               startSimilarFromModel]() -> Ptr {
        std::vector<Ptr> rows;
        const auto message = [this](const std::string& text, el::color colour) {
            auto t = std::make_shared<Text>(mTheme, text, 12.0f);
            t->Colour(colour).Alignment(Text::Align::Centre);
            return FixedHeight(60, t);
        };

        if (b->t3AudioMode)
        {
            if (b->t3Audio->busy && b->t3Audio->results.empty())
            {
                return message(b->t3Audio->status.empty() ? "Matching\xE2\x80\xA6" : b->t3Audio->status,
                               mTheme.TextMuted());
            }

            if (b->t3Audio->results.empty())
            {
                return message("Choose an audio file above and select a 2\xE2\x80\x93"
                               "60 s snippet, or click the wave "
                               "icon on any A2 model.",
                               mTheme.TextMuted());
            }
        }
        else
        {
            // The web UI's states (.resource-browser-empty).
            if (b->t3Favourites && !canListFavourites())
            {
                const bool pending = mSession.Tones().Tone3000SignInPending();
                auto signInBtn = std::make_shared<Button>(
                    mTheme, pending ? "Waiting for browser..." : "Sign in with Tone3000",
                    [this] { mSession.Tones().StartTone3000SignIn(); }, Button::Style::Primary);
                signInBtn->MinWidth(180).TextSize(metrics::kSmallText).Enabled(!pending);
                return Col({message("Sign in with your Tone3000 account to view your favourites.", mTheme.TextMuted()),
                            FixedHeight(36, Row({Stretch(), Middle(FixedHeight(32, signInBtn)), Stretch()}))});
            }

            if (mSession.Tones().Tone3000NeedsKey())
            {
                return message("Add a Tone3000 API key in Settings to browse.", mTheme.TextMuted());
            }

            if (b->t3LookingUp)
            {
                return message("Looking up model on Tone3000...", mTheme.TextMuted());
            }

            if (b->t3Loading)
            {
                return message("Loading...", mTheme.TextMuted());
            }

            if (!b->t3Error.empty())
            {
                return message("Error: " + b->t3Error, mTheme.Error());
            }

            if (b->t3Tones.empty())
            {
                return message(b->t3Favourites
                                   ? "No favourite tones found. Favourite them on Tone3000 first, then refresh."
                                   : "No tones found. Try a different search.",
                               mTheme.TextMuted());
            }
        }

        const float listWidth = std::min(944.0f, ViewSize().x - 16.0f) - 32.0f - 10.0f;

        // A model heard in the slot without importing it (the web UI's preview): its download,
        // then the engine plays it. "Loading..." until the download is in.
        const auto hear = [this, b, refillList](const t3::Tone& tone, const t3::Model& model) {
            b->t3Hearing = model.id;
            b->t3HearingTone = tone;
            b->t3HearingModel = model;
            b->t3HearingLoading = true;
            b->previewed = true;
            b->pickedFrom = static_cast<int>(Tab::Tone3000);
            b->selectedId.clear();
            b->selectedPath.clear();
            refillList();

            if (b->fillFooter)
            {
                b->fillFooter();
            }

            mSession.Tones().DownloadTone3000(
                model, b->resourceType,
                [this, b, refillList, id = model.id](const std::string& base64, const std::string& error) {
                    if (b->t3Hearing != id)
                    {
                        return;
                    }

                    b->t3HearingLoading = false;

                    if (!error.empty())
                    {
                        b->t3Hearing.clear();
                        ShowToast("Could not play the model", error, true);
                        refillList();
                        return;
                    }

                    mSession.Commands().PreviewRemoteResource(b->resourceType, "tone3000-preview:" + id, b->nodeId,
                                                              b->index, false, base64);
                    refillList();
                });
        };
        // The preview button on the model playing stops it: the slot gets back what it held.
        const auto stopHearing = [this, b, refillList] {
            mSession.Commands().CancelPreviewResource(b->nodeId, b->index, true);
            b->t3Hearing.clear();
            b->t3HearingTone.reset();
            b->t3HearingModel.reset();
            b->t3HearingLoading = false;
            b->previewed = false;
            refillList();

            if (b->fillFooter)
            {
                b->fillFooter();
            }
        };
        // Select (or a double click): the model into the slot, imported first unless the library
        // has it, and the dialog closed (selectAndImportModel).
        const auto take = [this, b, preview, refillList](const t3::Tone& tone, const t3::Model& model) {
            if (const auto* imported = t3::FindImported(mState, b->resourceType, model))
            {
                preview(imported->id, {});
                CloseOverlay();
                return;
            }

            if (mSession.Tones().IsImporting(model.id))
            {
                return;
            }

            const auto nodeId = b->nodeId, resourceType = b->resourceType;
            const int index = b->index;
            mSession.Tones().ImportTone3000(
                tone, model, resourceType, resourceType == "ir" ? b->role.gear : std::string(),
                [this, b, preview, nodeId, resourceType, index, name = model.name](const std::string& id,
                                                                                   const std::string& error) {
                    if (!error.empty())
                    {
                        ShowToast("Import failed", error, true);

                        if (b->open && b->fillList)
                        {
                            b->fillList();
                        }

                        return;
                    }

                    ShowToast("Imported", name, false);

                    if (b->open)
                    {
                        preview(id, {});
                        CloseOverlay();
                    }
                    else
                    {
                        mSession.Commands().SetNodeResource(nodeId, resourceType, id, index);
                    }
                });
            refillList();
        };

        const auto appendModelRow = [&](const t3::Tone& tone, const t3::Model& model) {
            auto modelRow =
                std::make_shared<BrowserRow>(mTheme, mIcons, model.name, FormatArchitectureBadge(model.architecture));
            modelRow->indent = true;
            const auto* imported = t3::FindImported(mState, b->resourceType, model);
            const bool hearing = b->t3Hearing == model.id;
            const auto importedId = imported != nullptr ? imported->id : std::string();
            modelRow->selected = hearing || (!importedId.empty() && importedId == b->selectedId);

            if (mSession.Tones().IsImporting(model.id))
            {
                modelRow->note = "Importing...";
            }
            else if (hearing)
            {
                modelRow->note = b->t3HearingLoading ? "Loading..." : "Playing";
                modelRow->noteColour = b->t3HearingLoading ? el::color{} : mTheme.Accent();
            }
            else if (imported != nullptr)
            {
                modelRow->note = "In library";
                modelRow->noteColour = mTheme.Success();
            }

            // A click hears it (from the library when it is there); a click on the one
            // loading or playing does nothing, its preview button stops it.
            const auto listen = [b, preview, refillList, hear, tone, model, importedId] {
                if (b->t3Hearing == model.id)
                {
                    return;
                }

                if (!importedId.empty())
                {
                    preview(importedId, {});
                    refillList();
                    return;
                }

                hear(tone, model);
            };
            modelRow->onClick = listen;
            modelRow->onDouble = [take, tone, model] { take(tone, model); };

            if (b->resourceType == "nam" && model.architecture == "2")
            {
                modelRow->actions.push_back(
                    {"wave", [startSimilarFromModel, tone, model](el::rect) { startSimilarFromModel(tone, model); }});
            }

            modelRow->actions.push_back({hearing && !b->t3HearingLoading ? "ui-stop" : "ui-play",
                                         [b, listen, stopHearing, id = model.id](el::rect) {
                                             if (b->t3Hearing == id)
                                             {
                                                 if (!b->t3HearingLoading)
                                                 {
                                                     stopHearing();
                                                 }

                                                 return;
                                             }

                                             listen();
                                         }});
            modelRow->button = "Select";
            modelRow->onButton = [take, tone, model] { take(tone, model); };
            rows.push_back(modelRow);
        };

        for (const auto& tone : b->t3Tones)
        {
            const bool open = b->t3Open == tone.id;
            const auto* models = open && !b->t3ModelsLoading && b->t3ModelsError.empty() ? &b->t3Models : nullptr;
            const t3::SimilarModel* similarMatch = nullptr;

            if (b->t3AudioMode)
            {
                if (const auto it = b->t3Audio->matchByToneId.find(tone.id); it != b->t3Audio->matchByToneId.end())
                {
                    similarMatch = &it->second;
                }
            }

            // Who, how many, how popular; a favourite's or audio match's gear (they span every gear); then
            // how much of it is in the library (.resource-browser-tone-imported).
            auto line =
                t3::ToneMetaLine(tone, b->resourceType, models != nullptr ? static_cast<int>(models->size()) : -1,
                                 b->t3Favourites || b->t3AudioMode);

            if (const auto badge = t3::ToneImportedBadge(mState, b->resourceType, tone, models); !badge.empty())
            {
                line += " \xC2\xB7 " + badge;
            }

            auto row =
                std::make_shared<BrowserRow>(mTheme, mIcons, tone.title.empty() ? "Untitled Tone" : tone.title, line);
            row->picture = [this, url = tone.imageUrl] { return RemoteImage(url); };
            row->pictureSlot = true; // .resource-browser-tone-image, or its placeholder

            if (similarMatch != nullptr)
            {
                row->note =
                    t3::FormatSimilarityPercent(similarMatch->similarity) + (open ? " \xE2\x96\xB4" : " \xE2\x96\xBE");
                row->noteColour = mTheme.Accent();
            }
            else
            {
                row->note = open ? "\xE2\x96\xB4" : "\xE2\x96\xBE";
            }

            if (mSession.Tones().Tone3000SignedIn())
            {
                row->star = mSession.Tones().IsTone3000Favorited(tone.id) ? 1 : 0;
                row->onStar = [this, tone] { mSession.Tones().ToggleTone3000Favorite(tone); };
            }

            row->onClick = [this, b, memory, tone, refillList] {
                if (b->t3Open == tone.id)
                {
                    b->t3Open.clear();
                    refillList();
                    return;
                }

                b->t3Open = tone.id;
                b->t3Section = "models";
                b->t3Models.clear();
                b->t3ModelsError.clear();
                const auto listed = ListedArch(b->resourceType, b->t3Arch);

                if (const auto* cached = memory->ModelsOf(tone.id, listed); cached != nullptr && !cached->empty())
                {
                    b->t3Models = *cached;
                    b->t3ModelsLoading = false;
                    refillList();
                    return;
                }

                b->t3ModelsLoading = true;
                refillList();
                const auto arrived = [weak = b->self, memory, id = tone.id, listed, generation = b->t3ModelsGeneration](
                                         const std::vector<t3::Model>& models, const std::string& error) {
                    const auto st = weak.lock();

                    if (!st || st->t3Open != id || st->t3ModelsGeneration != generation)
                    {
                        return;
                    }

                    st->t3Models = models;
                    st->t3ModelsError = models.empty() ? error : std::string();
                    st->t3ModelsLoading = false;

                    if (error.empty() && !models.empty())
                    {
                        memory->RememberModels(id, listed, models);
                    }

                    if (st->fillList)
                    {
                        st->fillList();
                    }
                };
                mSession.Tones().Tone3000Models(tone.id, listed, arrived);
            };
            rows.push_back(row);

            if (!open)
            {
                if (similarMatch != nullptr)
                {
                    appendModelRow(similarMatch->tone, similarMatch->model);
                }

                continue;
            }

            // Models | Details (.resource-browser-tone-section-tabs).
            auto sections = std::make_shared<Segmented>(mTheme, std::vector<std::string>{"Models", "Details"});
            sections->Select(b->t3Section == "details" ? 1 : 0);
            sections->onSelect = [b, refillList](int index) {
                b->t3Section = index == 1 ? "details" : "models";
                refillList();
            };
            rows.push_back(Pad(16, 4, 0, 4, FixedHeight(30, Row({FixedWidth(170, sections), Stretch()}))));

            const auto muted = [this](const std::string& text) -> Ptr {
                auto t = std::make_shared<Text>(mTheme, text, 12.0f);
                t->Colour(mTheme.TextMuted());
                return Pad(28, 0, 0, 0, FixedHeight(36, t));
            };

            if (b->t3Section == "details")
            {
                // renderToneDetails: badges, the description, the tags.
                const auto badge = [this](const std::string& label, const std::string& value) -> Ptr {
                    auto name = std::make_shared<Text>(mTheme, label, 10.5f);
                    name->Colour(mTheme.TextMuted()).Fixed(true);
                    auto text = std::make_shared<Text>(mTheme, value, 11.0f, Weight::SemiBold);
                    text->Colour(mTheme.Ink()).Fixed(true);
                    return Over(PadXY(8, 0, Middle(Row({name, HGap(5), text}))),
                                el::share(Surface(mTheme.Input(), mTheme.Border(), 4.0f)));
                };
                const auto user = tone.creatorUsername.empty() ? tone.creatorName : tone.creatorUsername;
                const int count = b->resourceType == "ir" && tone.irsCount > 0 ? tone.irsCount : tone.modelsCount;
                std::vector<Ptr> badges;

                for (const auto& [label, value] : std::vector<std::pair<std::string, std::string>>{
                         {"Gear", tone.gear.empty() ? "Unknown" : tone.gear},
                         {"Platform", tone.platform.empty() ? "Unknown" : tone.platform},
                         {"Models", std::to_string(count)},
                         {"Downloads", t3::FormatCount(std::max<std::int64_t>(0, tone.downloads))},
                         {"Author", user.empty() ? "Unknown" : user}})
                {
                    badges.push_back(badge(label, value));
                    badges.push_back(HGap(6));
                }

                badges.push_back(Stretch());
                auto description = tone.description.find_first_not_of(" \t\r\n") == std::string::npos
                                       ? std::string("No description provided.")
                                       : tone.description;
                auto paragraph = std::make_shared<Paragraph>(mTheme, description, listWidth - 40.0f, 11.5f);
                paragraph->Colour(mTheme.TextSecondary());
                std::vector<Ptr> tags;

                for (const auto& tag : tone.tags)
                {
                    tags.push_back(badge("", tag));
                    tags.push_back(HGap(4));
                }

                if (tags.empty())
                {
                    auto none = std::make_shared<Text>(mTheme, "No tags", 11.0f);
                    none->Colour(mTheme.TextMuted()).Fixed(true);
                    tags.push_back(none);
                }

                tags.push_back(Stretch());
                rows.push_back(Pad(28, 2, 0, 10,
                                   Col({FixedHeight(24, HScroll(Row(badges))), VGap(8), paragraph, VGap(8),
                                        FixedHeight(24, HScroll(Row(tags)))})));
                continue;
            }

            if (b->t3ModelsLoading)
            {
                rows.push_back(muted("Loading models..."));
                continue;
            }

            if (!b->t3ModelsError.empty())
            {
                rows.push_back(muted("Could not load models: " + b->t3ModelsError));
                continue;
            }

            if (b->t3Models.empty())
            {
                rows.push_back(muted("No models available."));
                continue;
            }

            // The bar over the models (renderToolbar): how many are in the library, and Import
            // All for the rest, counting through them while it works.
            if (b->t3Models.size() >= 2)
            {
                const auto total = b->t3Models.size();
                const auto imported = static_cast<std::size_t>(
                    std::count_if(b->t3Models.begin(), b->t3Models.end(), [this, b](const t3::Model& m) {
                        return t3::FindImported(mState, b->resourceType, m) != nullptr;
                    }));
                const auto importing = static_cast<std::size_t>(
                    std::count_if(b->t3Models.begin(), b->t3Models.end(),
                                  [this](const t3::Model& m) { return mSession.Tones().IsImporting(m.id); }));

                if (b->t3BulkTone == tone.id && importing == 0)
                {
                    b->t3BulkTone.clear();
                }

                const auto remaining = total - imported;
                std::string status;

                if (b->t3BulkTone == tone.id)
                {
                    const auto at = std::min(b->t3BulkTotal - std::min(importing, b->t3BulkTotal) + 1, b->t3BulkTotal);
                    status = "Importing " + std::to_string(at) + " of " + std::to_string(b->t3BulkTotal) + "...";
                }
                else
                {
                    status = remaining == 0
                                 ? "All " + std::to_string(total) + " models imported"
                                 : std::to_string(imported) + " of " + std::to_string(total) + " models imported";
                }

                auto statusText = std::make_shared<Text>(mTheme, status, 11.5f);
                statusText->Colour(mTheme.TextSecondary());
                std::vector<Ptr> bar{statusText, Stretch()};

                if (remaining > 0)
                {
                    auto all = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                    all->Size(imported > 0 ? 128.0f : 92.0f, 28)
                        .Label(imported > 0 ? "Import Remaining" : "Import All", 11.0f)
                        .Disabled(!b->t3BulkTone.empty());
                    all->onClick = [this, b, tone, refillList, remaining] {
                        b->t3BulkTone = tone.id;
                        b->t3BulkTotal = remaining;

                        for (const auto& m : b->t3Models)
                        {
                            if (t3::FindImported(mState, b->resourceType, m) == nullptr &&
                                !mSession.Tones().IsImporting(m.id))
                            {
                                mSession.Tones().ImportTone3000(
                                    tone, m, b->resourceType, b->resourceType == "ir" ? b->role.gear : std::string(),
                                    [this, b](const std::string&, const std::string& error) {
                                        if (!error.empty())
                                        {
                                            ShowToast("Could not import a model", error, true);
                                        }

                                        if (b->open && b->fillList)
                                        {
                                            b->fillList();
                                        }
                                    });
                            }
                        }

                        refillList();
                    };
                    bar.push_back(all);
                }

                rows.push_back(Pad(28, 0, 0, 2, FixedHeight(34, Row(bar))));
            }

            for (const auto& model : b->t3Models)
            {
                appendModelRow(tone, model);
            }
        }

        return Col(rows);
    };

    const auto tone3000Controls = [this, b, search, canListFavourites, makeAudioHost]() -> Ptr {
        const bool isNam = b->resourceType == "nam";

        if (!isNam && b->t3AudioMode)
        {
            b->t3AudioMode = false;
        }

        std::vector<std::string> modeLabels = isNam ? std::vector<std::string>{"Browse", "By Audio", "Favourites"}
                                                    : std::vector<std::string>{"Browse", "Favourites"};
        const int favIndex = isNam ? 2 : 1;
        const int currentIndex = b->t3AudioMode ? 1 : (b->t3Favourites ? favIndex : 0);
        const float modeWidth = isNam ? 256.0f : 170.0f;

        auto mode = std::make_shared<Segmented>(mTheme, std::move(modeLabels));
        mode->Select(currentIndex);

        if (isNam)
        {
            mode->Tooltip(1, "Match a guitar audio snippet against Tone3000 A2 captures");
        }

        mode->Tooltip(favIndex, canListFavourites() ? "Show your Tone3000 favourites"
                                                    : "Sign in with Tone3000 to view your favourites");
        mode->onSelect = [this, b, search, isNam, favIndex](int index) {
            const bool nextAudio = isNam && index == 1;
            const bool nextFav = index == favIndex;

            if (nextAudio == b->t3AudioMode && nextFav == b->t3Favourites)
            {
                return;
            }

            b->t3AudioMode = nextAudio;
            b->t3Favourites = nextFav;
            b->t3Open.clear();

            // Refilled once this click is over: the switch is in the row the refill replaces.
            mSession.View().post([weak = b->self, search] {
                if (const auto st = weak.lock(); st && st->fillControls)
                {
                    if (st->t3AudioMode)
                    {
                        st->t3Tones.clear();

                        for (const auto& match : st->t3Audio->results)
                        {
                            st->t3Tones.push_back(match.tone);
                        }

                        st->fillControls();

                        if (st->fillList)
                        {
                            st->fillList();
                        }

                        if (st->fillFooter)
                        {
                            st->fillFooter();
                        }
                    }
                    else
                    {
                        st->fillControls();
                        search(1, false);
                    }
                }
            });
        };

        if (b->t3AudioMode)
        {
            b->t3ControlsTwoRows = false;
            return Col({FixedHeight(30, Row({FixedWidth(modeWidth, mode), Stretch()})), VGap(8),
                        BuildTone3000AudioPanel(b->t3Audio, makeAudioHost())});
        }

        if (b->t3Favourites)
        {
            b->t3ControlsTwoRows = false;
            return Row({FixedWidth(modeWidth, mode), Stretch()});
        }

        if (!b->t3Box)
        {
            auto [element, box] = el::input_box(b->resourceType == "ir" ? "Search IRs..." : "Search amps and pedals...",
                                                Font(Weight::Regular), 1.0f);
            b->t3Box = box;
            b->t3Element = el::share(std::move(element));
            b->t3Box->set_text(b->t3Query);
            b->t3Box->on_text = [b](std::string_view text) { b->t3Query = std::string(text); };
            b->t3Box->on_enter = [b, search](std::string_view text) {
                b->t3Query = std::string(text);
                search(1, false);
                return true;
            };
        }

        auto go = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
        go->Size(72, 30).Label("Search", 11.5f);
        go->onClick = [search] { search(1, false); };

        const auto choice = [this, b, search](const std::string& label,
                                              std::vector<std::pair<std::string, std::string>> options,
                                              std::string Browser::* field, float width) {
            auto button = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            button->Size(width, 30).Label(label, 11.0f).Caret(true);
            button->onClick = [this, b, options, field, search, width, me = button.get()] {
                std::vector<MenuItem> items;

                for (const auto& [value, text] : options)
                {
                    items.push_back({text, b->*field == value, false, [b, field, value = value, search] {
                                         // Another architecture lists other models: the open
                                         // tone's, and any still on their way, go.
                                         if (field == &Browser::t3Arch && b->t3Arch != value)
                                         {
                                             b->t3Open.clear();
                                             b->t3Models.clear();
                                             b->t3ModelsError.clear();
                                             b->t3ModelsLoading = false;
                                             ++b->t3ModelsGeneration;
                                         }

                                         b->*field = value;
                                         b->fillControls();
                                         search(1, false);
                                     }});
                }

                OpenDropdown(me->Bounds(), std::move(items), std::max(150.0f, width));
            };
            return button;
        };
        const auto labelOf = [](const std::vector<std::pair<std::string, std::string>>& options,
                                const std::string& value) {
            for (const auto& [v, text] : options)
            {
                if (v == value)
                {
                    return text;
                }
            }

            return options.empty() ? std::string() : options.front().second;
        };
        // The web UI's selects: its sorts, and A2 first with Custom and any.
        const std::vector<std::pair<std::string, std::string>> sorts{
            {"downloads-all-time", "Popular"}, {"newest", "Recent"}, {"trending", "Trending"}};
        const std::vector<std::pair<std::string, std::string>> architectures{
            {"2", "A2"}, {"1", "A1"}, {"custom", "Custom"}, {"", "Any Architecture"}};

        const float gearWidth = b->resourceType == "ir" ? 150.0f : 120.0f;
        std::vector<Ptr> filters{choice(labelOf(b->role.gears, b->t3Gear), b->role.gears, &Browser::t3Gear, gearWidth),
                                 HGap(6), choice(labelOf(sorts, b->t3Sort), sorts, &Browser::t3Sort, 96)};
        float filtersWidth = gearWidth + 6.0f + 96.0f;

        if (b->resourceType == "nam")
        {
            filters.push_back(HGap(6));
            filters.push_back(choice(labelOf(architectures, b->t3Arch), architectures, &Browser::t3Arch, 132));
            filtersWidth += 6.0f + 132.0f;
        }

        // Keep at least 160 px for the search box; wrap filters onto a second row on narrow windows.
        const float inner = std::min(944.0f, ViewSize().x - 16.0f) - 32.0f;
        b->t3ControlsTwoRows = 170.0f + 8.0f + 160.0f + 8.0f + 72.0f + 8.0f + filtersWidth > inner;

        if (b->t3ControlsTwoRows)
        {
            filters.push_back(Stretch());
            return Col({FixedHeight(30, Row({FixedWidth(170, mode), HGap(8),
                                             WidthRange(120.0f, el::full_extent, b->t3Element), HGap(8), go})),
                        VGap(6), FixedHeight(30, Row(filters))});
        }

        std::vector<Ptr> row{
            FixedWidth(170, mode), HGap(8), WidthRange(160.0f, el::full_extent, b->t3Element), HGap(8), go, HGap(8)};
        row.insert(row.end(), filters.begin(), filters.end());
        return Row(row);
    };

    // ── The dialog ──────────────────────────────────────────────────────────────
    b->fillTabs = [this, b] {
        auto tab = [this, b](const char* label, Tab which) {
            auto t = std::make_shared<TextTab>(mTheme, label, b->tab == which, 13.0f, 36.0f, 38.0f);
            t->onClick = [this, b, which] {
                if (b->tab == which)
                {
                    return;
                }

                b->tab = which;

                // Tone 3000 opens on the selected model's tone collection (via content hash if
                // not yet attributed), else on its popular tones for the slot's gear.
                if (which == Tab::Tone3000 && !b->t3Loading && !b->t3LookingUp)
                {
                    bool startedLookup = false;

                    if (!b->selectedId.empty() && !mSession.Tones().Tone3000NeedsKey())
                    {
                        if (const auto* chosen = mState.FindLibraryResource(b->resourceType, b->selectedId);
                            chosen != nullptr && !t3::SourceToneOf(*chosen) &&
                            FolderToneLookup::CanLookUpEntry(*chosen))
                        {
                            const auto hash = MetaText(chosen->metadata, "contentHash");
                            const auto arch = MetaText(chosen->metadata, "architectureVersion");

                            if (!hash.empty() && mResourceBrowserLookedUpHashes.insert(hash).second)
                            {
                                startedLookup = true;
                                b->t3LookingUp = true;
                                const int seq = ++b->t3Sequence;
                                mSession.FolderLookup().LookUpEntry(
                                    b->resourceType, b->selectedId,
                                    [weak = b->self, seq, arch](const EntryLookupResult& result) {
                                        const auto st = weak.lock();

                                        if (!st || st->t3Sequence != seq)
                                        {
                                            return;
                                        }

                                        st->t3LookingUp = false;

                                        if (result.found && result.tone && st->openSource)
                                        {
                                            st->openSource(*result.tone, arch);
                                            return;
                                        }

                                        if (st->tab == Tab::Tone3000 && st->t3Tones.empty() && st->searchTone3000)
                                        {
                                            st->searchTone3000(1, false);
                                        }
                                        else if (st->fillList)
                                        {
                                            st->fillList();
                                        }
                                    });
                            }
                        }
                    }

                    if (!startedLookup && b->t3Tones.empty() && b->searchTone3000)
                    {
                        b->searchTone3000(1, false);
                    }
                }

                mSession.View().post([weak = b->self] {
                    if (const auto st = weak.lock())
                    {
                        st->fillTabs();
                        st->fillControls();
                        st->fillList();
                        st->fillFooter();
                    }
                });
            };
            return t;
        };
        // Tone 3000 can be switched off in Settings > Features, as in the web UI.
        std::vector<Ptr> tabs{HGap(4), tab("Library", Tab::Library)};

        if (!b->onPick)
        {
            tabs.push_back(tab("Folder", Tab::Folder));
        }

        if (!b->onPick && guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::Tone3000))
        {
            tabs.push_back(tab("Tone 3000", Tab::Tone3000));
        }

        tabs.push_back(Stretch());

        if (b->tab == Tab::Tone3000)
        {
            auto brandLabel = std::make_shared<Text>(mTheme, "Powered by", 11.0f);
            brandLabel->Colour(mTheme.TextMuted());
            auto logoClick = std::make_shared<BrandLogo>(mTheme, mIcons, "tone3000-logo", 98.0f, 15.0f, [this] {
                mSession.Commands().OpenUrl("https://www.tone3000.com");
            });
            tabs.push_back(Middle(FixedWidth(68, brandLabel)));
            tabs.push_back(HGap(6));
            tabs.push_back(Middle(logoClick));
            tabs.push_back(HGap(12));
        }

        Fill(*b->tabs, Row(tabs));
    };
    b->fillControls = [this, b, libraryControls, folderControls, tone3000Controls] {
        auto content = b->tab == Tab::Library  ? libraryControls()
                       : b->tab == Tab::Folder ? folderControls()
                                               : tone3000Controls();
        const float library = (b->controlsTwoRows ? 34.0f + 6.0f + 30.0f : 34.0f) + (b->tagBar ? 6.0f + 28.0f : 0.0f);
        const float t3Height = b->t3AudioMode ? 30.0f + 8.0f + Tone3000AudioPanelHeight(*b->t3Audio)
                                              : (b->t3ControlsTwoRows && !b->t3Favourites ? 66.0f : 30.0f);
        const float height = b->tab == Tab::Folder ? 68.0f : b->tab == Tab::Library ? library : t3Height;
        Fill(*b->controls, FixedHeight(height, content));
        mSession.View().layout();
        mSession.View().refresh();
    };
    b->fillList = [this, b, libraryList, folderList, tone3000List] {
        if (b->tab != Tab::Folder)
        {
            b->folderRows.reset(); // back on the Folder tab, its list starts at the top
        }

        Fill(*b->list, VScroll(Pad(0, 0, 10, 0,
                                   b->tab == Tab::Library  ? libraryList()
                                   : b->tab == Tab::Folder ? folderList()
                                                           : tone3000List())));
        mSession.View().layout();
        mSession.View().refresh();
    };
    b->fillFooter = [this, b, search, canListFavourites, entryFor, saveFolderFile] {
        std::vector<Ptr> row;

        // Tone 3000's age, Refresh and pages go under its list (.resource-browser-pagination),
        // keeping Refresh reachable even on an empty favourites list.
        const bool blockedT3 = (b->t3Favourites && !canListFavourites()) || mSession.Tones().Tone3000NeedsKey();

        if (b->tab == Tab::Tone3000 && !blockedT3 && !b->t3AudioMode)
        {
            std::vector<Ptr> pagerRow;

            if (b->t3FetchedAt)
            {
                auto age = std::make_shared<Text>(
                    mTheme, "Updated " + DescribeTone3000ResultsAge(*b->t3FetchedAt, std::chrono::system_clock::now()),
                    11.0f);
                age->Colour(mTheme.TextMuted()).Fixed(true);
                pagerRow.push_back(Middle(age));
                pagerRow.push_back(HGap(8));
            }

            auto refresh = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
            refresh->Size(68, 28).Label("Refresh", 11.0f).Disabled(b->t3Loading);
            refresh->Tooltip("Fetch these results from Tone3000 again");
            refresh->onClick = [b, search] { search(b->t3Page, true); };
            pagerRow.push_back(refresh);
            pagerRow.push_back(Stretch());

            if (!b->t3Tones.empty())
            {
                auto prev = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
                prev->Size(60, 28).Label("Prev", 11.0f).Disabled(b->t3Loading || b->t3Page <= 1);
                prev->onClick = [b, search] { search(b->t3Page - 1, false); };
                auto next = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
                next->Size(60, 28).Label("Next", 11.0f).Disabled(b->t3Loading || b->t3Page >= b->t3Pages);
                next->onClick = [b, search] { search(b->t3Page + 1, false); };
                const std::string pageLabel =
                    b->t3Pages > 1 ? "Page " + std::to_string(b->t3Page) + " of " + std::to_string(b->t3Pages)
                                   : "Page " + std::to_string(b->t3Page);
                auto page = std::make_shared<Text>(mTheme, pageLabel, 11.0f);
                page->Colour(mTheme.TextSecondary()).Fixed(true);
                pagerRow.push_back(prev);
                pagerRow.push_back(HGap(6));
                pagerRow.push_back(Middle(page));
                pagerRow.push_back(HGap(6));
                pagerRow.push_back(next);
            }

            Fill(*b->pager, FixedHeight(38, Pad(0, 8, 0, 0, Row(pagerRow))));
        }
        else
        {
            Fill(*b->pager, FixedHeight(0, std::make_shared<el::element>()));
        }

        // What a click and a double click do (.resource-browser-footer-hint).
        auto hint = std::make_shared<Text>(mTheme,
                                           b->onPick ? "Double click an item to choose it."
                                                     : "Select an item to preview it in the current signal chain, "
                                                       "double click to select and return to the effect.",
                                           11.5f);
        hint->Colour(mTheme.TextSecondary());
        row = {Middle(hint), HGap(12)};

        // Cancel is the secondary button, OK the primary (.btn-secondary, .btn-primary).
        auto cancel = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        cancel->Size(64, 30).Label("Cancel", 11.5f);
        cancel->onClick = [this, b] {
            // A Tone3000 audition ends and the engine puts back what the slot held.
            if (!b->t3Hearing.empty())
            {
                mSession.Commands().CancelPreviewResource(b->nodeId, b->index, true);
                b->t3Hearing.clear();
                b->previewed = false;
            }

            // Put back what the slot held before anything was heard.
            if (b->previewed && !b->onPick)
            {
                if (b->hadOriginal && b->original.IsLibraryRef())
                {
                    mSession.Commands().SetNodeResource(b->nodeId, b->resourceType, b->original.resourceId, b->index);
                }
                else if (b->hadOriginal && b->original.IsFilePath())
                {
                    mSession.Commands().SetNodeResourceFile(b->nodeId, b->resourceType,
                                                            guitarfx::util::PathToUtf8(b->original.filePath), b->index);
                }
                else
                {
                    mSession.Commands().SetNodeResource(b->nodeId, b->resourceType, {}, b->index);
                }
            }

            b->previewed = false;
            b->pickedFrom = -1;
            CloseOverlay();
        };
        auto ok = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
        ok->Size(44, 30).Label("OK", 11.5f).Disabled(!b->previewed);
        ok->onClick = [this, b, entryFor, saveFolderFile] {
            if (b->onPick)
            {
                auto pick = b->onPick;
                const auto id = b->selectedId;
                CloseOverlay();

                if (!id.empty())
                {
                    pick(id);
                }

                return;
            }

            // A Tone3000 model being auditioned is imported and kept.
            if (!b->t3Hearing.empty() && b->t3HearingTone && b->t3HearingModel)
            {
                const auto nodeId = b->nodeId, resourceType = b->resourceType;
                const int index = b->index;
                mSession.Commands().CancelPreviewResource(nodeId, index, false);
                mSession.Tones().ImportTone3000(
                    *b->t3HearingTone, *b->t3HearingModel, resourceType,
                    resourceType == "ir" ? b->role.gear : std::string(),
                    [this, nodeId, resourceType, index](const std::string& id, const std::string& error) {
                        if (!error.empty())
                        {
                            ShowToast("Could not import the model", error, true);
                        }
                        else
                        {
                            mSession.Commands().SetNodeResource(nodeId, resourceType, id, index);
                        }
                    });
                b->t3Hearing.clear();
                b->previewed = false;
                CloseOverlay();
                return;
            }

            // A file heard from a folder joins the library (in place), or picks the entry it is.
            if (b->previewed && b->selectedId.empty() && !b->selectedPath.empty())
            {
                for (const auto& f : mState.resourceFolder.files)
                {
                    if (f.path != b->selectedPath)
                    {
                        continue;
                    }

                    if (const auto* entry = entryFor(f))
                    {
                        mSession.Commands().SetNodeResource(b->nodeId, b->resourceType, entry->id, b->index);
                    }
                    else
                    {
                        saveFolderFile(f, std::nullopt, std::nullopt, std::nullopt, true);
                    }

                    break;
                }
            }

            b->previewed = false;
            CloseOverlay();
        };
        row.push_back(cancel);
        row.push_back(HGap(8));
        row.push_back(ok);
        Fill(*b->footer, Row(row));
        mSession.View().layout();
        mSession.View().refresh();
    };

    // The folder to show first:
    // 1. In-session last location for this slot
    // 2. Configured default folder for this role
    // 3. Persisted last location for this slot/role
    // 4. Global active root or first root
    {
        const auto list = roots();
        const auto active = mState.appSettings.value(kActiveRootSetting, std::string());
        std::string path;

        const auto tryCandidate = [&](const std::string& candRootId, const std::string& candPath) -> bool {
            if (candRootId.empty())
            {
                return false;
            }

            for (const auto& [id, name, rootPath] : list)
            {
                if (id == candRootId)
                {
                    b->rootId = id;
                    path = IsPathWithinRoot(candPath, rootPath) ? candPath : rootPath;
                    return true;
                }
            }

            return false;
        };

        bool resolved = tryCandidate(memory->sessionFolderRootId, memory->sessionFolderPath);

        if (!resolved)
        {
            if (const auto def = defaultLocationForRole())
            {
                resolved = tryCandidate(def->first, def->second);
            }
        }

        if (!resolved)
        {
            if (const auto locations = mState.appSettings.find(kLastLocationsSetting);
                locations != mState.appSettings.end() && locations->is_object())
            {
                const auto roleKey = RoleContextKey(b->role.context);
                const nlohmann::json* last = nullptr;

                if (locations->contains(b->role.context) && (*locations)[b->role.context].is_object())
                {
                    last = &(*locations)[b->role.context];
                }
                else if (locations->contains(roleKey) && (*locations)[roleKey].is_object())
                {
                    last = &(*locations)[roleKey];
                }

                if (last != nullptr)
                {
                    resolved = tryCandidate(last->value("rootId", std::string()), last->value("path", std::string()));
                }
            }
        }

        if (!resolved)
        {
            resolved = tryCandidate(active, std::string());
        }

        if (!resolved && !list.empty())
        {
            b->rootId = std::get<0>(list.front());
            path = std::get<2>(list.front());
        }
        else if (!resolved)
        {
            b->rootId.clear();
        }

        if (!path.empty())
        {
            b->pendingRestoreScroll = true;
            mSession.Commands().ListResourceFolder(path);
        }
    }

    // The engine's answers: a folder listed or picked, the library grown (an import done).
    b->subscriptions.push_back(mSession.Client().Subscribe(Topic::ResourceFolders, [this, b, openFolder] {
        if (!mState.pickedResourceFolder.empty())
        {
            // A folder just added: kept as a root, shared with the web UI, and opened.
            const auto path = mState.pickedResourceFolder;
            mSession.Client().MutableState().pickedResourceFolder.clear();
            auto rootsJson = mState.appSettings.value(kRootsSetting, nlohmann::json::array());

            if (!rootsJson.is_array())
            {
                rootsJson = nlohmann::json::array();
            }

            std::string id;

            for (const auto& r : rootsJson)
            {
                if (r.is_object() && r.value("path", "") == path)
                {
                    id = r.value("id", "");
                }
            }

            if (id.empty())
            {
                id = "root-" + std::to_string(std::hash<std::string>{}(path) % 1000000007ull);
                const auto slash = path.find_last_of("/\\");
                rootsJson.push_back({{"id", id},
                                     {"label", slash == std::string::npos ? path : path.substr(slash + 1)},
                                     {"path", path}});
                mSession.Commands().SetSetting(kRootsSetting, rootsJson);
            }

            b->rootId = id;
            mSession.Commands().SetSetting(kActiveRootSetting, id);
            b->tab = Tab::Folder;
            b->fillTabs();
            openFolder(path);
        }

        if (b->tab == Tab::Folder)
        {
            b->fillControls();
            b->fillList();
        }
    }));
    const auto librarySignature = [this, b] {
        std::size_t hash =
            std::hash<std::string>{}(mState.appSettings.value("resources.library.groupPacks", nlohmann::json()).dump());
        const auto mix = [&hash](const std::string& text) {
            hash = hash * 1099511628211ull ^ std::hash<std::string>{}(text);
        };

        if (const auto it = mState.resources.find(b->resourceType); it != mState.resources.end())
        {
            for (const auto& r : it->second)
            {
                mix(r.id);
                mix(r.name);
                mix(r.category);
                mix(r.description);
                mix(r.filePath);
                mix(r.fileMissing ? "1" : "0");
                mix(r.metadata.dump());

                for (const auto& t : r.tags)
                {
                    mix(t);
                }
            }
        }

        mix(mState.appSettings.value("resources.favorites", nlohmann::json()).dump());
        return hash;
    };
    b->librarySignature = librarySignature();
    b->subscriptions.push_back(mSession.Client().Subscribe(Topic::Resources, [this, b, librarySignature] {
        const auto now = librarySignature();

        if (now == b->librarySignature)
        {
            mSession.View().refresh();
            return;
        }

        b->librarySignature = now;

        if (b->fillList)
        {
            if (b->tab != Tab::Folder)
            {
                b->fillControls();
            }

            b->fillList();

            if (!b->pendingRevealId.empty() && b->selectedId == b->pendingRevealId)
            {
                b->pendingRevealId.clear();

                if (b->showSelected)
                {
                    b->showSelected();
                }
            }
        }
    }));
    // A star turned on or off (an appSettingChanged, on the Session topic) redraws the stars.
    const auto favouritesNow = [this] {
        return mState.appSettings.value("resources.favorites", nlohmann::json()).dump();
    };
    b->subscriptions.push_back(mSession.Client().Subscribe(
        Topic::Session, [b, favouritesNow, last = std::make_shared<std::string>(favouritesNow())] {
            if (auto now = favouritesNow(); now != *last)
            {
                *last = std::move(now);

                if (b->fillList)
                {
                    b->fillList();
                }
            }
        }));
    // The engine saying which tone pictures the Library and Folder rows show: what it lacks is
    // fetched (and handed back to it to keep), and the rows redraw.
    b->subscriptions.push_back(mSession.Client().Subscribe(Topic::Thumbnails, [this, b] {
        if (b->thumbnails)
        {
            b->thumbnails->Update();
        }

        mSession.View().refresh();
    }));
    // A tone's picture arriving (a Tone3000 result's, or a library row's thumbnail), an import
    // moving on, or Tone3000 sign-in finishing while the Favourites view is open.
    b->toneListener = mSession.Tones().AddListener(
        [this, b, lastSignedIn = std::make_shared<bool>(mSession.Tones().Tone3000SignedIn()),
         lastPending = std::make_shared<bool>(mSession.Tones().Tone3000SignInPending()),
         lastFavVersion = std::make_shared<int>(mSession.Tones().Tone3000FavoritesVersion())] {
            if (b->thumbnails)
            {
                b->thumbnails->Update();
            }

            const bool signedIn = mSession.Tones().Tone3000SignedIn();
            const bool pending = mSession.Tones().Tone3000SignInPending();
            const int favVersion = mSession.Tones().Tone3000FavoritesVersion();
            const bool signInChanged = signedIn != *lastSignedIn;
            const bool pendingChanged = pending != *lastPending;
            const bool favChanged = favVersion != *lastFavVersion;
            *lastSignedIn = signedIn;
            *lastPending = pending;
            *lastFavVersion = favVersion;

            if (b->open && b->tab == Tab::Tone3000)
            {
                if (b->t3Favourites && signInChanged && b->searchTone3000)
                {
                    if (b->fillControls)
                    {
                        b->fillControls();
                    }

                    b->searchTone3000(1, true);
                    return;
                }

                if (signInChanged && signedIn)
                {
                    mSession.Tones().EnsureTone3000FavoritesLoaded();
                }

                if ((signInChanged || favChanged || (b->t3Favourites && pendingChanged)) && b->fillList)
                {
                    b->fillList();
                    return;
                }
            }

            mSession.View().refresh();
        });

    b->fillTabs();
    b->fillControls();
    b->fillList();
    b->fillFooter();

    // The chosen Library row brought into view once the dialog has its size.
    const auto showSelected = [this](std::weak_ptr<Browser> weak) {
        mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), weak] {
            const auto st = weak.lock();
            const auto row = st && alive.lock() && st->tab == Tab::Library ? st->selectedRow.lock() : nullptr;

            if (row)
            {
                mSession.View().layout();
                mSession.View().in_context_do(
                    *row, [](const el::context& ctx) { el::scrollable::find(ctx).scroll_into_view(ctx.bounds); });
                mSession.View().refresh();
            }
        });
    };
    b->showSelected = [showSelected, weak = std::weak_ptr<Browser>(state)] { showSelected(weak); };

    // A tone on the Tone 3000 tab with its models, as a click on it asks (models fetched before
    // are used again); a pack that cannot be listed tries content-hash recovery before leaving the
    // Library showing the model (the web UI's openSourceTone and fallBackToLibrary).
    auto openSourceImpl = std::make_shared<std::function<void(const t3::Tone&, const std::string&, bool)>>();
    *openSourceImpl = [this, showSelected, libraryFilter, memory, openSourceImpl, weak = std::weak_ptr<Browser>(state)](
                          const t3::Tone& tone, const std::string& arch, bool allowHashFallback) {
        const auto st = weak.lock();

        if (!st || !st->fillTabs)
        {
            return;
        }

        const auto fallBack = [this, showSelected, libraryFilter, weak](const std::string& reason) {
            const auto st = weak.lock();

            if (!st || !st->fillTabs)
            {
                return;
            }

            ShowToast("Tone3000 pack unavailable", reason + " Showing the model in your library instead.", false);
            st->tab = Tab::Library;
            const auto shown = FilterLibrary(mState, st->resourceType, libraryFilter(), st->selectedId);

            if (std::none_of(shown.begin(), shown.end(),
                             [&st](const LibraryResource* r) { return r->id == st->selectedId; }))
            {
                st->query.clear();
                st->favouritesOnly = false;

                if (st->searchBox)
                {
                    st->searchBox->set_text("");
                }
            }

            st->fillTabs();
            st->fillControls();
            st->fillList();
            st->fillFooter();
            showSelected(weak);
        };

        st->tab = Tab::Tone3000;
        st->t3Query.clear();
        st->t3Arch = SourceArch(st->resourceType, arch);
        ++st->t3ModelsGeneration; // models still on their way for another tone or filter
        st->t3ModelsError.clear();
        st->t3Page = st->t3Pages = 1;
        st->t3Loading = false;
        st->t3LookingUp = false;
        st->t3Error.clear();
        ++st->t3Sequence; // a search still on its way must not replace it
        st->t3Tones = {tone};

        if (mSession.Tones().Tone3000SignedIn())
        {
            mSession.Tones().EnsureTone3000FavoritesLoaded();
        }

        st->t3Open = tone.id;
        st->t3Models.clear();
        st->t3ModelsLoading = true;

        if (st->t3Box)
        {
            st->t3Box->set_text("");
        }

        if (const auto* cached = memory->ModelsOf(tone.id, ListedArch(st->resourceType, st->t3Arch));
            cached != nullptr && !cached->empty())
        {
            st->t3Models = *cached;
            st->t3ModelsLoading = false;
        }

        st->fillTabs();
        st->fillControls();
        st->fillList();
        st->fillFooter();

        if (!st->t3ModelsLoading)
        {
            return;
        }

        if (mSession.Tones().Tone3000NeedsKey())
        {
            st->t3ModelsLoading = false;
            st->t3Open.clear();
            mSession.View().post([fallBack] { fallBack("Add a Tone3000 API key in Settings to browse."); });
            return;
        }

        const auto finishModels = [this, fallBack, memory, openSourceImpl, weak, id = tone.id, arch,
                                   allowHashFallback](const std::vector<t3::Model>& models, const std::string& error,
                                                      const std::string& resolvedArch) {
            const auto st = weak.lock();

            if (!st)
            {
                return;
            }

            st->t3Models = models;
            st->t3ModelsLoading = false;

            if (!error.empty() || models.empty())
            {
                // If the saved toneId failed or is empty, try recovering via content hash first.
                if (allowHashFallback && !st->selectedId.empty())
                {
                    if (const auto* chosen = mState.FindLibraryResource(st->resourceType, st->selectedId);
                        chosen != nullptr && FolderToneLookup::CanLookUpEntry(*chosen))
                    {
                        const int seq = st->t3Sequence;
                        st->t3LookingUp = true;

                        if (st->fillList)
                        {
                            st->fillList();
                        }

                        const auto reason = !error.empty() ? "Its models could not be loaded (" + error + ")."
                                                           : std::string("It has no models to show.");
                        mSession.FolderLookup().LookUpEntry(
                            st->resourceType, st->selectedId,
                            [weak, seq, id, arch, openSourceImpl, fallBack, reason](const EntryLookupResult& result) {
                                const auto st = weak.lock();

                                if (!st || st->t3Sequence != seq)
                                {
                                    return;
                                }

                                st->t3LookingUp = false;

                                if (result.found && result.tone && result.tone->id != id && *openSourceImpl)
                                {
                                    (*openSourceImpl)(*result.tone, arch, false);
                                    return;
                                }

                                st->t3Open.clear();
                                fallBack(reason);
                            });
                        return;
                    }
                }

                st->t3Open.clear();
                fallBack(!error.empty() ? "Its models could not be loaded (" + error + ")."
                                        : std::string("It has no models to show."));
                return;
            }

            if (st->t3Arch != resolvedArch)
            {
                st->t3Arch = resolvedArch;

                if (st->fillControls)
                {
                    st->fillControls();
                }
            }

            memory->RememberModels(id, resolvedArch, models);

            if (st->fillList)
            {
                st->fillList();
                st->fillFooter();
            }
        };

        const auto listed = ListedArch(st->resourceType, st->t3Arch);
        mSession.Tones().Tone3000Models(
            tone.id, listed,
            [this, finishModels, weak, id = tone.id, listed,
             generation = st->t3ModelsGeneration](const std::vector<t3::Model>& models, const std::string& error) {
                const auto st = weak.lock();

                if (!st || st->t3Open != id || st->t3ModelsGeneration != generation)
                {
                    return;
                }

                // If filtering to one architecture showed at most the imported model itself, check
                // without an architecture filter so the rest of the collection can be shown.
                if (error.empty() && !listed.empty() && models.size() == 1)
                {
                    mSession.Tones().Tone3000Models(
                        id, "",
                        [finishModels, weak, id, listed, generation, models](const std::vector<t3::Model>& allModels,
                                                                             const std::string& allError) {
                            const auto st = weak.lock();

                            if (!st || st->t3Open != id || st->t3ModelsGeneration != generation)
                            {
                                return;
                            }

                            if (allError.empty() && allModels.size() > models.size())
                            {
                                finishModels(allModels, {}, {});
                            }
                            else
                            {
                                finishModels(models, {}, listed);
                            }
                        });
                    return;
                }

                finishModels(models, error, listed);
            });
    };
    b->openSource = [openSourceImpl](const t3::Tone& tone, const std::string& arch) {
        (*openSourceImpl)(tone, arch, true);
    };

    if (sourceTone)
    {
        b->openSource(*sourceTone, sourceArch);
    }
    else if (b->tab == Tab::Tone3000 && b->t3Tones.empty())
    {
        // Back on Tone 3000 with nothing kept (the last search was still on its way).
        b->searchTone3000(b->t3Page, false);
    }

    auto cancel = [this, b] {
        // The x is Cancel, as in the web UI.
        if (b->previewed && !b->onPick)
        {
            if (b->hadOriginal && b->original.IsLibraryRef())
            {
                mSession.Commands().SetNodeResource(b->nodeId, b->resourceType, b->original.resourceId, b->index);
            }
            else if (b->hadOriginal && b->original.IsFilePath())
            {
                mSession.Commands().SetNodeResourceFile(b->nodeId, b->resourceType,
                                                        guitarfx::util::PathToUtf8(b->original.filePath), b->index);
            }
            else
            {
                mSession.Commands().SetNodeResource(b->nodeId, b->resourceType, {}, b->index);
            }
        }

        b->pickedFrom = -1;
        CloseOverlay();
    };

    // The list is what this opens for: its search box waits for a tap.
    if (mKeyboard)
    {
        mKeyboard->OpenQuietly();
    }

    const auto view = ViewSize();
    // A short window (800x480) keeps the margins round the dialog and between its parts small, so
    // the list shows four rows under the search and filters.
    const bool short_ = view.y < 560.0f;
    ShowDialog({.title = title.empty() ? b->role.title : title,
                .body = Col({FixedHeight(38, b->tabs),
                             FixedHeight(1, Fill(mTheme.ModalRule(), std::make_shared<el::element>())),
                             VGap(short_ ? 8 : 12), b->controls, VGap(short_ ? 6 : 10), b->list, b->pager}),
                .footerLeft = b->footer,
                .width = std::min(944.0f, view.x - 16.0f),
                .height = std::max(320.0f, view.y - (short_ ? 16.0f : 40.0f)),
                .padX = 16.0f,
                .padY = 10.0f,
                .onClose = cancel,
                .stretch = true});
    showSelected(state);
    mOnOverlayClosed = [this, state, memory, openSourceImpl] {
        state->open = false;
        // Kept for the slot's next open; a list still on its way is asked for again then.
        memory->tab = static_cast<int>(state->tab);
        memory->category = state->category;
        memory->query = state->query;
        memory->arch = state->arch;
        memory->creator = state->creator;
        memory->tags = state->tags;
        memory->favouritesOnly = state->favouritesOnly;
        memory->openPacks = state->openPacks;
        memory->t3Query = state->t3Query;
        memory->t3Gear = state->t3Gear;
        memory->t3Favourites = state->t3Favourites;
        memory->t3Sort = state->t3Sort;
        memory->t3Arch = state->t3Arch;
        memory->t3Page = state->t3Page;
        memory->t3Pages = state->t3Pages;
        memory->t3Tones = state->t3Loading ? std::vector<t3::Tone>() : state->t3Tones;
        memory->t3FetchedAt = state->t3Loading ? std::nullopt : state->t3FetchedAt;
        memory->t3Open = state->t3ModelsLoading ? std::string() : state->t3Open;
        memory->t3Models = state->t3ModelsLoading ? std::vector<t3::Model>() : state->t3Models;

        if (!memory->t3Open.empty() && !memory->t3Models.empty())
        {
            memory->RememberModels(memory->t3Open, ListedArch(state->resourceType, state->t3Arch), memory->t3Models);
        }

        // A choice kept: the slot's arrows walk the list it came from.
        if (state->pickedFrom >= 0)
        {
            memory->stepFrom = state->pickedFrom;
            memory->folderFiles = state->pickedFrom == static_cast<int>(Tab::Folder)
                                      ? state->listedFiles
                                      : std::vector<ResourceFolderListing::File>();
        }

        mSession.Tones().RemoveListener(state->toneListener);
        state->subscriptions.clear();
        state->thumbnailFor = nullptr;
        state->thumbnails.reset();
        state->fillTabs = state->fillControls = state->fillList = state->fillFooter = nullptr;
        state->searchTone3000 = nullptr;
        state->openSource = nullptr;
        *openSourceImpl = nullptr;
    };
    (void)commands;
}

namespace
{
/// Where a slot's previous or next lands, worked out from the list it walks.
struct SlotStep
{
    bool possible = false;
    std::string resourceId, filePath; // a library entry or a folder file
    std::optional<t3::Tone> tone;     // a Tone3000 model, imported first
    std::optional<t3::Model> model;
    std::string fetchToneId; // a tone whose models are not known yet
};

/// The slot's library list for its arrows: its category (else everything), its browser's
/// other filters, in the order the browser draws it.
std::vector<const LibraryResource*> SlotLibraryList(const ClientState& state, const std::string& resourceType,
                                                    const SlotRole& role, const ResourceBrowserMemory& memory,
                                                    const std::string& currentId)
{
    ResourceFilter filter;
    filter.query = memory.query;
    filter.architecture = memory.arch.empty() ? std::string("all") : memory.arch;
    filter.creator = memory.creator.empty() ? std::string("all") : memory.creator;
    filter.tags = memory.tags;
    filter.favouritesOnly = memory.favouritesOnly;

    // What the browser last showed; before it has been opened, the slot's own category, or the
    // loaded entry's when it is elsewhere (as the browser opens).
    if (memory.category)
    {
        filter.category = memory.category->empty() ? std::string("all") : *memory.category;
    }
    else
    {
        const auto available = LibraryCategories(state, resourceType);
        const auto hint = resourceType == "ir" ? std::string(role.gear == "space" ? "reverb" : "cab") : role.gear;
        filter.category = ResolveLibraryCategoryFromHint(hint, available).value_or("all");
        const auto* current = currentId.empty() ? nullptr : state.FindLibraryResource(resourceType, currentId);
        const auto own = current == nullptr          ? std::string()
                         : current->category.empty() ? std::string("Uncategorized")
                                                     : current->category;

        if (current != nullptr && filter.category != "all" && filter.category != own)
        {
            filter.category =
                std::find(available.begin(), available.end(), own) != available.end() ? own : std::string("all");
        }
    }

    auto list = NavigationOrder(state, FilterLibrary(state, resourceType, filter, currentId));

    // A category with nothing in it would leave the arrows nothing to do.
    if (list.empty() && filter.category != "all")
    {
        filter.category = "all";
        list = NavigationOrder(state, FilterLibrary(state, resourceType, filter, currentId));
    }

    std::erase_if(list, [](const LibraryResource* r) { return r->fileMissing; });
    return list;
}

SlotStep NextInSlotList(const ClientState& state, const std::string& resourceType, const SlotRole& role,
                        const ResourceBrowserMemory& memory, const guitarfx::ResourceRef* current, int delta)
{
    SlotStep step;
    const auto currentId = current != nullptr ? current->resourceId : std::string();
    const auto currentPath = current != nullptr ? guitarfx::util::PathToUtf8(current->filePath) : std::string();
    const int direction = delta >= 0 ? 1 : -1;

    // Tone3000: the results' models in order, tone after tone, and no further at either end.
    if (memory.stepFrom == 2 && !memory.t3Tones.empty())
    {
        std::string modelId, toneId;

        if (const auto* resource = currentId.empty() ? nullptr : state.FindLibraryResource(resourceType, currentId))
        {
            modelId = MetaText(resource->metadata, "modelId");
            toneId = MetaText(resource->metadata, "toneId");
        }

        if (modelId.empty() && currentId.rfind("tone3000:", 0) == 0)
        {
            modelId = currentId.substr(9, currentId.find(':', 9) - 9);
        }

        // The models the results' filter lists; another filter's are fetched again.
        const auto arch = ListedArch(resourceType, memory.t3Arch);
        const auto modelsOf = [&memory, &arch](const std::string& id) { return memory.ModelsOf(id, arch); };
        int toneAt = -1, modelAt = -1;

        for (int t = 0; t < static_cast<int>(memory.t3Tones.size()) && modelAt < 0; ++t)
        {
            const auto& tone = memory.t3Tones[static_cast<std::size_t>(t)];
            const auto* models = modelsOf(tone.id);

            for (int m = 0; models != nullptr && m < static_cast<int>(models->size()); ++m)
            {
                if (!modelId.empty() && (*models)[static_cast<std::size_t>(m)].id == modelId)
                {
                    toneAt = t;
                    modelAt = m;
                }
            }

            toneAt = modelAt < 0 && !toneId.empty() && tone.id == toneId ? t : toneAt;
        }

        // Within the tone, else into the next tone along (its models fetched first).
        if (toneAt >= 0 && modelAt >= 0)
        {
            const auto& models = *modelsOf(memory.t3Tones[static_cast<std::size_t>(toneAt)].id);
            const int next = modelAt + direction;

            if (next >= 0 && next < static_cast<int>(models.size()))
            {
                step.possible = true;
                step.tone = memory.t3Tones[static_cast<std::size_t>(toneAt)];
                step.model = models[static_cast<std::size_t>(next)];
                return step;
            }
        }

        const int toneCount = static_cast<int>(memory.t3Tones.size());

        for (int t = toneAt < 0 ? (direction > 0 ? 0 : toneCount - 1) : toneAt + direction; t >= 0 && t < toneCount;
             t += direction)
        {
            const auto& tone = memory.t3Tones[static_cast<std::size_t>(t)];
            const auto* models = modelsOf(tone.id);

            if (models == nullptr)
            {
                step.possible = true;
                step.fetchToneId = tone.id;
                return step;
            }

            if (!models->empty())
            {
                step.possible = true;
                step.tone = tone;
                step.model = direction > 0 ? models->front() : models->back();
                return step;
            }
        }

        return step;
    }

    // The folder: its files of this type as the Folder tab listed them, round and round.
    if (memory.stepFrom == 1 && !memory.folderFiles.empty())
    {
        const auto& files = memory.folderFiles;
        const auto it = std::find_if(files.begin(), files.end(), [&](const ResourceFolderListing::File& f) {
            return (!currentPath.empty() && f.path == currentPath) ||
                   (!currentId.empty() && f.inLibrary && f.libraryId == currentId);
        });
        const int count = static_cast<int>(files.size());
        const int at = it == files.end() ? -1 : static_cast<int>(it - files.begin());
        const int next = at < 0 ? (direction > 0 ? 0 : count - 1) : ((at + direction) % count + count) % count;

        if (at >= 0 && next == at)
        {
            return step;
        }

        const auto& file = files[static_cast<std::size_t>(next)];
        step.possible = true;
        step.resourceId = file.inLibrary ? file.libraryId : std::string();
        step.filePath = file.inLibrary ? std::string() : file.path;
        return step;
    }

    // The library as the slot's browser filters it, round and round.
    const auto list = SlotLibraryList(state, resourceType, role, memory, currentId);

    if (list.empty())
    {
        return step;
    }

    const auto it = std::find_if(list.begin(), list.end(), [&](const LibraryResource* r) {
        return (!currentId.empty() && r->id == currentId) || (!currentPath.empty() && r->filePath == currentPath);
    });
    const int count = static_cast<int>(list.size());
    const int at = it == list.end() ? -1 : static_cast<int>(it - list.begin());
    const int next = at < 0 ? (direction > 0 ? 0 : count - 1) : ((at + direction) % count + count) % count;

    if (at >= 0 && next == at)
    {
        return step;
    }

    step.possible = true;
    step.resourceId = list[static_cast<std::size_t>(next)]->id;
    return step;
}

const guitarfx::ResourceRef* SlotResourceRef(const guitarfx::GraphNode& node, int resourceIndex)
{
    const auto index = static_cast<std::size_t>(std::max(0, resourceIndex));
    const auto* ref = index < node.resources.size() ? &node.resources[index] : nullptr;
    return ref != nullptr && (ref->IsLibraryRef() || ref->IsFilePath()) ? ref : nullptr;
}
} // namespace

bool Shell::CanStepSlotResource(const std::string& nodeId, const std::string& resourceType, int resourceIndex,
                                int delta)
{
    const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;

    if (node == nullptr)
    {
        return false;
    }

    const auto role = RoleFor(mState, *node, resourceType, resourceIndex);
    const auto it = mResourceBrowserMemory.find(resourceType + ":" + role.context);
    const ResourceBrowserMemory none;
    const auto& memory = it != mResourceBrowserMemory.end() && it->second ? *it->second : none;
    return NextInSlotList(mState, resourceType, role, memory, SlotResourceRef(*node, resourceIndex), delta).possible;
}

void Shell::StepSlotResource(const std::string& nodeId, const std::string& resourceType, int resourceIndex, int delta)
{
    const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;

    if (node == nullptr)
    {
        return;
    }

    const auto role = RoleFor(mState, *node, resourceType, resourceIndex);
    auto& slot = mResourceBrowserMemory[resourceType + ":" + role.context];

    if (!slot)
    {
        slot = std::make_shared<ResourceBrowserMemory>();
    }

    const auto memory = slot;

    if (memory->stepping)
    {
        return; // a Tone3000 step still fetching or importing: this click would repeat it
    }

    const auto step = NextInSlotList(mState, resourceType, role, *memory, SlotResourceRef(*node, resourceIndex), delta);
    auto& commands = mSession.Commands();

    if (!step.possible)
    {
        return;
    }

    if (!step.resourceId.empty())
    {
        commands.SetNodeResource(nodeId, resourceType, step.resourceId, resourceIndex);
        return;
    }

    if (!step.filePath.empty())
    {
        commands.SetNodeResourceFile(nodeId, resourceType, step.filePath, resourceIndex);
        return;
    }

    const auto alive = std::weak_ptr<bool>(mAlive);

    // The next tone's models, then the step again from there.
    if (!step.fetchToneId.empty())
    {
        memory->stepping = true;
        const auto listed = ListedArch(resourceType, memory->t3Arch);
        mSession.Tones().Tone3000Models(
            step.fetchToneId, listed,
            [this, alive, memory, nodeId, resourceType, resourceIndex, delta, listed,
             toneId = step.fetchToneId](const std::vector<t3::Model>& models, const std::string& error) {
                memory->stepping = false;

                if (!alive.lock())
                {
                    return;
                }

                if (!error.empty())
                {
                    ShowToast("Could not list the tone's models", error, true);
                    return;
                }

                memory->RememberModels(toneId, listed, models);
                StepSlotResource(nodeId, resourceType, resourceIndex, delta);
            });
        return;
    }

    if (!step.tone || !step.model)
    {
        return;
    }

    if (const auto* imported = t3::FindImported(mState, resourceType, *step.model))
    {
        commands.SetNodeResource(nodeId, resourceType, imported->id, resourceIndex);
        return;
    }

    memory->stepping = true;
    mSession.Tones().ImportTone3000(
        *step.tone, *step.model, resourceType, resourceType == "ir" ? role.gear : std::string(),
        [this, alive, memory, nodeId, resourceType, resourceIndex](const std::string& id, const std::string& error) {
            memory->stepping = false;

            if (!alive.lock())
            {
                return;
            }

            if (!error.empty())
            {
                ShowToast("Could not import the model", error, true);
                return;
            }

            mSession.Commands().SetNodeResource(nodeId, resourceType, id, resourceIndex);
        });
}
} // namespace nanoq::ui
