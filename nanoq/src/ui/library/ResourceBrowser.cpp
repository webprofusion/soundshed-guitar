// The model and IR chooser, as the web UI's resource browser (ui-components/modals/
// resource-browser-modal.html, ts/resourceBrowser/): a dialog with two top-level tabs for a
// node's slot - the consolidated Library (with Folders mode in its rail, ResourceBrowserLibrary.h)
// and Tone 3000 through Soundshed's relay. A click loads the choice into the node at once, so it
// can be heard; OK keeps it, Cancel puts back what the slot held.

#include "config/AppConfig.generated.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/library/ResourceBrowserLibrary.h"
#include "ui/library/ResourceBrowserParts.h"
#include "ui/library/ResourceRow.h"
#include "ui/library/Tone3000AudioPanel.h"
#include "ui/widgets/VirtualList.h"

#include "dsp/EffectGuids.h"
#include "ui/UiText.h"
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
// Stepping sources matching NextInSlotList: 0 Library, 1 Folder, 2 Tone3000.
constexpr int kStepLibrary = 0;
constexpr int kStepFolder = 1;
constexpr int kStepTone3000 = 2;
constexpr float kNarrowBrowser = 480.0f; // under this, an upright phone, its rows are shorter or on two lines
constexpr float kLowSearch = 100.0f;     // the least search box beside Tone 3000's filters on a low page

/// A search's line in the middle of a framed box, where a press anywhere in the box is on the line.
/// (An `el::input_box` in a frame draws one of its own inside it, and takes presses only there.)
class SearchField final : public el::proxy_base
{
  public:
    SearchField(const Theme& theme, const std::shared_ptr<el::basic_input_box>& box)
        : mFace(theme.Input(), theme.Border(), 6.0f),
          mLine(el::share(el::scroller(el::hold(box), el::no_scrollbars | el::no_vscroll)))
    {
    }

    el::element& subject() override
    {
        return *mLine;
    }

    const el::element& subject() const override
    {
        return *mLine;
    }

    el::view_limits limits(const el::basic_context& ctx) const override
    {
        return {{2.0f * kPadX, mLine->limits(ctx).min.y}, {el::full_extent, el::full_extent}};
    }

    void draw(const el::context& ctx) override
    {
        mFace.draw(ctx);
        el::proxy_base::draw(ctx);
    }

    void prepare_subject(el::context& ctx) override
    {
        const float height = std::min(ctx.bounds.height(), mLine->limits(ctx).min.y);
        ctx.bounds.left += kPadX;
        ctx.bounds.right -= kPadX;
        ctx.bounds.top += std::floor((ctx.bounds.height() - height) * 0.5f) + kTail;
        ctx.bounds.bottom = ctx.bounds.top + height;
    }

    void prepare_subject(el::context& ctx, el::point& p) override
    {
        const bool inside = ctx.bounds.includes(p);
        prepare_subject(ctx);

        if (inside)
        {
            p.x = std::clamp(p.x, ctx.bounds.left, ctx.bounds.right - 1.0f);
            p.y = std::clamp(p.y, ctx.bounds.top, ctx.bounds.bottom - 1.0f);
        }
    }

  private:
    static constexpr float kPadX = 10.0f;
    static constexpr float kTail = 2.0f; // half of what a TextLine has below its text, which is centred without it

    Surface mFace;
    Ptr mLine;
};
} // namespace

/// What a slot's browser had when it closed, put back when it opens again: the tab, the
/// consolidated Library/Folders state, and the Tone3000 search with its results and open tone.
struct ResourceBrowserMemory
{
    int tab = 0; // 0 = Library (consolidated Library + Folders), 1 = Tone3000
    PickerLibraryMemorySnapshot libraryMemory;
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
    int stepFrom = kStepLibrary;
    std::vector<ResourceFolderListing::File> folderFiles; // the Folder list then shown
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
        return Tr("common.custom");
    }

    return arch.front() == 'A' || arch.front() == 'a' ? arch : "A" + arch;
}
} // namespace

float Shell::ResourceBrowserWidth() const
{
    // As if a page had a dialog's 16 px at its sides, where it has 14.
    return mWide ? std::min(944.0f, ViewSize().x - 16.0f) : PageArea().width() + 4.0f;
}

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

        std::shared_ptr<PickerLibraryPane> libraryPane;
        Ptr libraryView;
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
        int t3ControlRows =
            1; // Tone 3000's search over its filters on a narrow window, and under its tabs on an upright phone
        bool open = true;                 // until the dialog closes
        std::weak_ptr<el::element> layer; // the dialog

        SlotPtr tabs = MakeSlot(), body = MakeSlot(), controls = MakeSlot(), list = MakeSlot(), footer = MakeSlot();
        SlotPtr pager = MakeSlot(); // Tone 3000's Refresh + Prev / Page / Next, under its list
        std::function<void()> fillTabs, fillBody, fillControls, fillList, fillFooter, showSelected;
        std::function<void(int, bool)> searchTone3000;
        std::shared_ptr<el::basic_input_box> t3Box;
        Ptr t3Element;
        std::vector<Subscription> subscriptions;
        int toneListener = 0;
        // The Tone3000 pictures the Library and Folder rows show (uiclient/ResourceThumbnails.h).
        std::unique_ptr<ResourceThumbnailFetcher> thumbnails;
        std::function<std::shared_ptr<artist::image>(const std::string&)> thumbnailFor;
        std::weak_ptr<Browser> self;
        std::function<void(const std::string&)> onPick; // pick only: what to do with the choice
        int pickedFrom = -1;                            // 0 Library, 1 Folder, 2 Tone3000; -1 for none kept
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
    const bool tone3000On = IsFeatureEnabled(mState, Feature::OnlineTones);
    auto& memorySlot = mResourceBrowserMemory[resourceType + ":" + b->role.context + (b->onPick ? ":pick" : "")];

    if (!memorySlot)
    {
        memorySlot = std::make_shared<ResourceBrowserMemory>();
        memorySlot->t3Gear = b->role.gear;
        memorySlot->t3Arch = resourceType == "nam" ? "2" : "";
    }

    const auto memory = memorySlot;
    b->tab = memory->tab == 1 ? Tab::Tone3000 : Tab::Library;
    b->tab = b->onPick || (b->tab == Tab::Tone3000 && !tone3000On) ? Tab::Library : b->tab;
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
    const auto preview = [this, b](const std::string& id, const std::string& path, bool fromFolder = false) {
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
        b->pickedFrom = b->tab == Tab::Tone3000 ? kStepTone3000 : (fromFolder ? kStepFolder : kStepLibrary);

        if (b->libraryPane)
        {
            b->libraryPane->SyncSelection(id, path);
        }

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

    // ── Consolidated Library (+ Folders) pane ────────────────────────────────────
    {
        PickerLibraryPane::Config cfg;
        cfg.nodeId = b->nodeId;
        cfg.resourceType = b->resourceType;
        cfg.resourceIndex = b->index;
        cfg.role = b->role;
        cfg.categoryHint = category;
        cfg.pickOnly = static_cast<bool>(b->onPick);
        cfg.dialogWidth = ResourceBrowserWidth();
        cfg.selectedId = b->selectedId;
        cfg.selectedPath = b->selectedPath;
        cfg.memory = memory->libraryMemory;
        cfg.callbacks.thumbnails = b->thumbnails.get();
        cfg.callbacks.thumbnailFor = b->thumbnailFor;
        cfg.callbacks.onPreview = [preview](const std::string& id, const std::string& path, bool fromFolder) {
            preview(id, path, fromFolder);
        };
        cfg.callbacks.onConfirm = [this, b, preview](const std::string& id, const std::string& path, bool fromFolder) {
            if (b->onPick)
            {
                auto pick = b->onPick;
                CloseOverlayLayer(b->layer);

                if (!id.empty())
                {
                    pick(id);
                }

                return;
            }

            preview(id, path, fromFolder);

            if (fromFolder && id.empty() && !path.empty() && b->libraryPane)
            {
                b->libraryPane->ConfirmFolderFile(path);
            }

            b->previewed = false;
            CloseOverlayLayer(b->layer);
        };
        cfg.callbacks.onBrowseFile = [this, b, &commands] {
            commands.BrowseNodeResource(b->nodeId, b->resourceType, b->index,
                                        b->resourceType == "ir"
                                            ? (b->role.gear == "space" ? "reverb" : "cab")
                                            : (b->role.gear.empty() ? Tr("library.local") : b->role.gear));
            b->previewed = true;
            b->fillFooter();
        };
        cfg.callbacks.onOpenSource = [b](const t3::Tone& tone, const std::string& arch) {
            if (b->openSource)
            {
                b->openSource(tone, arch);
            }
        };
        b->libraryPane = std::make_shared<PickerLibraryPane>(*this, std::move(cfg));
        b->libraryView = b->libraryPane->Build();
    }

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

        // The browser's only owner is its close handler: a reply after the dialog went finds it gone.
        const auto done = [this, weak = b->self, sequence, cacheReq](const t3::Page<t3::Tone>& result,
                                                                     const std::string& error) {
            const auto st = weak.lock();

            if (!st || sequence != st->t3Sequence)
            {
                return;
            }

            st->t3Loading = false;
            st->t3Error = error;
            st->t3Tones = result.items;
            st->t3Pages = result.totalPages;

            if (error.empty())
            {
                const auto fetchedAt = std::chrono::system_clock::now();
                st->t3FetchedAt = fetchedAt;
                guitarfx::uiclient::Tone3000CachedResults entry;
                entry.request = cacheReq;
                entry.tones = result.items;
                entry.page = st->t3Page;
                entry.totalPages = std::max(1, result.totalPages);
                entry.fetchedAt = fetchedAt;
                mResourceBrowserT3Cache.Store(std::move(entry));
            }
            else
            {
                st->t3FetchedAt.reset();
            }

            if (st->fillList)
            {
                st->fillList();
            }

            if (st->fillFooter)
            {
                st->fillFooter();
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
        const float listWidth = ResourceBrowserWidth() - 32.0f;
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
                req.title = Tr("tone3000.chooseAudioFile");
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
                return message(b->t3Audio->status.empty() ? Tr("common.matching") : b->t3Audio->status,
                               mTheme.TextMuted());
            }

            if (b->t3Audio->results.empty())
            {
                return message(Tone3000AudioEmptyText(*b->t3Audio, Tr("tone3000.chooseAnAudioFileAbove")),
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
                    mTheme, pending ? Tr("tone3000.waitingForBrowser") : Tr("common.signInWithTone3000"),
                    [this] { mSession.Tones().StartTone3000SignIn(); }, Button::Style::Primary);
                signInBtn->MinWidth(180).TextSize(metrics::kSmallText).Enabled(!pending);
                return Col({message(Tr("library.signInWithYourTone3000"), mTheme.TextMuted()),
                            FixedHeight(36, Row({Stretch(), Middle(FixedHeight(32, signInBtn)), Stretch()}))});
            }

            if (mSession.Tones().Tone3000NeedsKey())
            {
                return message(Tr("tone3000.addATone3000ApiKey"), mTheme.TextMuted());
            }

            if (b->t3LookingUp)
            {
                return message(Tr("library.lookingUpModelOnTone3000"), mTheme.TextMuted());
            }

            if (b->t3Loading)
            {
                return message(Tr("common.loading2"), mTheme.TextMuted());
            }

            if (!b->t3Error.empty())
            {
                return message(Tr("common.error2", {{"message", b->t3Error}}), mTheme.Error());
            }

            if (b->t3Tones.empty())
            {
                return message(b->t3Favourites ? Tr("tone3000.noFavouriteTonesFoundFavourite")
                                               : Tr("tone3000.noTonesFoundTryA"),
                               mTheme.TextMuted());
            }
        }

        const float listWidth = ResourceBrowserWidth() - 32.0f - 10.0f;

        // A model heard in the slot without importing it (the web UI's preview): its download,
        // then the engine plays it. "Loading..." until the download is in.
        const auto hear = [this, b, refillList](const t3::Tone& tone, const t3::Model& model) {
            b->t3Hearing = model.id;
            b->t3HearingTone = tone;
            b->t3HearingModel = model;
            b->t3HearingLoading = true;
            b->previewed = true;
            b->pickedFrom = kStepTone3000;
            b->selectedId.clear();
            b->selectedPath.clear();
            refillList();

            if (b->fillFooter)
            {
                b->fillFooter();
            }

            mSession.Tones().DownloadTone3000(
                model, b->resourceType,
                [this, weak = b->self, refillList, id = model.id](const std::string& base64, const std::string& error) {
                    const auto st = weak.lock();

                    if (!st || st->t3Hearing != id)
                    {
                        return;
                    }

                    st->t3HearingLoading = false;

                    if (!error.empty())
                    {
                        st->t3Hearing.clear();
                        ShowToast(Tr("library.couldNotPlayTheModel"), error, true);
                        refillList();
                        return;
                    }

                    mSession.Commands().PreviewRemoteResource(st->resourceType, "tone3000-preview:" + id, st->nodeId,
                                                              st->index, false, base64);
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
                CloseOverlayLayer(b->layer);
                return;
            }

            if (mSession.Tones().IsImporting(model.id))
            {
                return;
            }

            const auto nodeId = b->nodeId, resourceType = b->resourceType;
            const auto presetId = mState.activePresetId;
            const int index = b->index;
            mSession.Tones().ImportTone3000(
                tone, model, resourceType, resourceType == "ir" ? b->role.gear : std::string(),
                [this, alive = std::weak_ptr<bool>(mAlive), weak = b->self, preview, presetId, nodeId, resourceType,
                 index, name = model.name](const std::string& id, const std::string& error) {
                    if (!alive.lock())
                    {
                        return;
                    }

                    // The dialog may have closed while the model downloaded: the slot still gets it
                    // only if the same preset and node are still active.
                    const auto st = weak.lock();

                    if (!error.empty())
                    {
                        ShowToast(Tr("common.importFailed"), error, true);

                        if (st && st->open && st->fillList)
                        {
                            st->fillList();
                        }

                        return;
                    }

                    ShowToast(Tr("common.imported2"), name, false);

                    if (st && st->open)
                    {
                        preview(id, {});
                        CloseOverlayLayer(st->layer);
                    }
                    else if (mState.activePresetId == presetId && mState.activePreset &&
                             mState.activePreset->graph.FindNode(nodeId) != nullptr)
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
                modelRow->note = Tr("common.importing");
            }
            else if (hearing)
            {
                modelRow->note = b->t3HearingLoading ? Tr("common.loading2") : Tr("common.playing2");
                modelRow->noteColour = b->t3HearingLoading ? el::color{} : mTheme.Accent();
            }
            else if (imported != nullptr)
            {
                modelRow->note = Tr("common.inLibrary");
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
            modelRow->button = Tr("common.select2");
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

            auto row = std::make_shared<BrowserRow>(mTheme, mIcons,
                                                    tone.title.empty() ? Tr("common.untitledTone") : tone.title, line);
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
            auto sections = std::make_shared<Segmented>(
                mTheme, std::vector<std::string>{Tr("common.models"), Tr("common.details")});
            sections->Select(b->t3Section == "details" ? 1 : 0);
            sections->onSelect = [b, refillList](int index) {
                b->t3Section = index == 1 ? "details" : "models";
                refillList();
            };
            rows.push_back(Pad(BrowserRow::kGroupIndent, 4, BrowserRow::kGroupIndent, 4,
                               FixedHeight(30, Row({FixedWidth(170, sections), Stretch()}))));

            const auto muted = [this](const std::string& text) -> Ptr {
                auto t = std::make_shared<Text>(mTheme, text, 12.0f);
                t->Colour(mTheme.TextMuted());
                return Pad(28, 0, 0, 0, FixedHeight(36, t));
            };

            if (b->t3Section == "details")
            {
                // renderToneDetails: badges, the description, the tags.
                const auto badge = [this](const std::string& label, const std::string& value) -> Ptr {
                    auto name = std::make_shared<Text>(mTheme, label, 11.0f);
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
                         {Tr("common.gear"), tone.gear.empty() ? Tr("common.unknown") : tone.gear},
                         {Tr("library.platform"), tone.platform.empty() ? Tr("common.unknown") : tone.platform},
                         {Tr("common.models"), std::to_string(count)},
                         {Tr("common.downloads2"), t3::FormatCount(std::max<std::int64_t>(0, tone.downloads))},
                         {Tr("common.author"), user.empty() ? Tr("common.unknown") : user}})
                {
                    badges.push_back(badge(label, value));
                    badges.push_back(HGap(6));
                }

                badges.push_back(Stretch());
                auto description = tone.description.find_first_not_of(" \t\r\n") == std::string::npos
                                       ? std::string(Tr("common.noDescriptionProvided"))
                                       : tone.description;
                const float detailsMargin = listWidth > 520.0f ? BrowserRow::kGroupIndent : 12.0f;
                auto paragraph = std::make_shared<Paragraph>(
                    mTheme, description, std::max(180.0f, listWidth - 2.0f * detailsMargin - 24.0f), 11.5f);
                paragraph->Colour(mTheme.TextSecondary());
                std::vector<Ptr> tags;

                for (const auto& tag : tone.tags)
                {
                    tags.push_back(badge("", tag));
                    tags.push_back(HGap(4));
                }

                if (tags.empty())
                {
                    auto none = std::make_shared<Text>(mTheme, Tr("common.noTags"), 11.0f);
                    none->Colour(mTheme.TextMuted()).Fixed(true);
                    tags.push_back(none);
                }

                tags.push_back(Stretch());
                rows.push_back(Pad(detailsMargin, 2, detailsMargin, 10,
                                   Over(PadXY(12, 10,
                                              Col({FixedHeight(24, HScroll(Row(badges))), VGap(8), paragraph, VGap(8),
                                                   FixedHeight(24, HScroll(Row(tags)))})),
                                        el::share(Surface(mTheme.Card(), mTheme.Border(), 6.0f)))));
                continue;
            }

            if (b->t3ModelsLoading)
            {
                rows.push_back(muted(Tr("common.loadingModels")));
                continue;
            }

            if (!b->t3ModelsError.empty())
            {
                rows.push_back(muted(Tr("tone3000.couldNotLoadModels", {{"error", b->t3ModelsError}})));
                continue;
            }

            if (b->t3Models.empty())
            {
                rows.push_back(muted(Tr("tone3000.noModelsAvailable")));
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
                    status = Tr("common.importingOf", {{"total", at}, {"total2", b->t3BulkTotal}});
                }
                else
                {
                    status = remaining == 0
                                 ? Tr("tone3000.allModelsImported", {{"count", total}})
                                 : Tr("tone3000.ofModelsImported", {{"imported", imported}, {"count", total}});
                }

                auto statusText = std::make_shared<Text>(mTheme, status, 11.5f);
                statusText->Colour(mTheme.TextSecondary());
                std::vector<Ptr> bar{statusText, Stretch()};

                if (remaining > 0)
                {
                    auto all = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                    all->Size(imported > 0 ? 128.0f : 92.0f, 28)
                        .Label(imported > 0 ? Tr("common.importRemaining") : Tr("common.importAll"), 11.0f)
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
                                    [this, alive = std::weak_ptr<bool>(mAlive),
                                     weak = b->self](const std::string&, const std::string& error) {
                                        if (!alive.lock())
                                        {
                                            return;
                                        }

                                        if (!error.empty())
                                        {
                                            ShowToast(Tr("library.couldNotImportAModel"), error, true);
                                        }

                                        if (const auto st = weak.lock(); st && st->open && st->fillList)
                                        {
                                            st->fillList();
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

        const bool offersAudio = isNam && OffersTone3000AudioMode(b->t3AudioMode);
        std::vector<std::string> modeLabels =
            offersAudio ? std::vector<std::string>{Tr("common.browse"), Tr("common.byAudio"), Tr("common.favourites")}
                        : std::vector<std::string>{Tr("common.browse"), Tr("common.favourites")};
        const int favIndex = offersAudio ? 2 : 1;
        const int currentIndex = b->t3AudioMode ? 1 : (b->t3Favourites ? favIndex : 0);
        const float modeWidth = offersAudio ? 256.0f : 170.0f;

        auto mode = std::make_shared<Segmented>(mTheme, std::move(modeLabels));
        mode->Select(currentIndex);

        if (offersAudio)
        {
            mode->Tooltip(1, Tr("library.matchAGuitarAudioSnippet"));
        }

        mode->Tooltip(favIndex, canListFavourites() ? Tr("tone3000.showYourTone3000Favourites")
                                                    : Tr("common.signInWithTone3000To"));
        mode->onSelect = [this, b, search, offersAudio, favIndex](int index) {
            const bool nextAudio = offersAudio && index == 1;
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
            b->t3ControlRows = 1;
            return Col({FixedHeight(30, Row({FixedWidth(modeWidth, mode), Stretch()})), VGap(8),
                        BuildTone3000AudioPanel(b->t3Audio, makeAudioHost())});
        }

        if (b->t3Favourites)
        {
            b->t3ControlRows = 1;
            return Row({FixedWidth(modeWidth, mode), Stretch()});
        }

        if (!b->t3Box)
        {
            b->t3Box = std::make_shared<TextLine>(b->resourceType == "ir" ? Tr("common.searchIrs")
                                                                          : Tr("tone3000.searchAmpsAndPedals"),
                                                  Font(Weight::Regular));
            b->t3Element = std::make_shared<SearchField>(mTheme, b->t3Box);
            b->t3Box->set_text(b->t3Query);
            b->t3Box->on_text = [b](std::string_view text) { b->t3Query = std::string(text); };
            b->t3Box->on_enter = [b, search](std::string_view text) {
                b->t3Query = std::string(text);
                search(1, false);
                return true;
            };
        }

        auto go = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
        go->Size(72, 30).Label(Tr("common.search"), 11.5f);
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
        const std::vector<std::pair<std::string, std::string>> sorts{{"downloads-all-time", Tr("common.popular")},
                                                                     {"newest", Tr("common.recent")},
                                                                     {"trending", Tr("common.trending")}};
        const std::vector<std::pair<std::string, std::string>> architectures{
            {"2", "A2"}, {"1", "A1"}, {"custom", Tr("common.custom")}, {"", Tr("common.any")}};

        // A page too low for two lines has all of it on one, with narrower choices, and Enter searches.
        const bool low = LowPage();
        const float gearWidth = b->resourceType == "ir" ? (low ? 116.0f : 150.0f) : (low ? 96.0f : 120.0f);
        const float sortWidth = low ? 80.0f : 96.0f, archWidth = low ? 64.0f : 84.0f;
        std::vector<Ptr> filters{choice(labelOf(b->role.gears, b->t3Gear), b->role.gears, &Browser::t3Gear, gearWidth),
                                 HGap(6), choice(labelOf(sorts, b->t3Sort), sorts, &Browser::t3Sort, sortWidth)};
        float filtersWidth = gearWidth + 6.0f + sortWidth;

        if (b->resourceType == "nam")
        {
            filters.push_back(HGap(6));
            auto archBtn = choice(labelOf(architectures, b->t3Arch), architectures, &Browser::t3Arch, archWidth);
            archBtn->Tooltip(Tr("common.architecture"));
            archBtn->AccessName(Tr("common.architecture"));
            filters.push_back(std::move(archBtn));
            filtersWidth += 6.0f + archWidth;
        }

        // Keep at least 160 px for the search box; wrap filters onto a second row on narrow windows.
        const float inner = ResourceBrowserWidth() - 32.0f;

        if (low)
        {
            const float search = inner - modeWidth - 8.0f - 8.0f - filtersWidth;
            b->t3ControlRows = search >= kLowSearch ? 1 : 2;
            std::vector<Ptr> line{FixedWidth(modeWidth, mode), HGap(8),
                                  WidthRange(kLowSearch, el::full_extent, b->t3Element)};

            if (b->t3ControlRows == 2)
            {
                filters.push_back(Stretch());
                return Col({FixedHeight(30, Row(line)), VGap(6), FixedHeight(30, Row(filters))});
            }

            line.push_back(HGap(8));
            line.insert(line.end(), filters.begin(), filters.end());
            return Row(line);
        }

        b->t3ControlRows = 170.0f + 8.0f + 160.0f + 8.0f + 72.0f + 8.0f + filtersWidth <= inner ? 1
                           : modeWidth + 8.0f + 120.0f + 8.0f + 72.0f <= inner                  ? 2
                                                                                                : 3;

        if (b->t3ControlRows == 3)
        {
            filters.push_back(Stretch());
            return Col({FixedHeight(30, Row({FixedWidth(modeWidth, mode), Stretch()})), VGap(6),
                        FixedHeight(30, Row({WidthRange(120.0f, el::full_extent, b->t3Element), HGap(8), go})), VGap(6),
                        FixedHeight(30, Row(filters))});
        }

        if (b->t3ControlRows == 2)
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
    const auto isShort = [this] { return ViewSize().y < 560.0f; };
    // A page too low for them has the tabs in its one line.
    const auto tabsInBar = [this] { return LowPage(); };
    b->fillTabs = [this, b, tabsInBar] {
        auto tab = [this, b, tabsInBar](const char* label, Tab which) {
            auto t =
                std::make_shared<TextTab>(mTheme, label, b->tab == which, 13.0f, tabsInBar() ? 18.0f : 36.0f, 38.0f);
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
                        st->fillBody();
                        st->fillControls();
                        st->fillList();
                        st->fillFooter();
                    }
                });
            };
            return t;
        };
        // Consolidated Library (with Folders mode) + Tone 3000 (when enabled).
        std::vector<Ptr> tabs{HGap(4), tab(Tr("common.library"), Tab::Library)};

        if (!b->onPick && guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::OnlineTones))
        {
            tabs.push_back(tab(Tr("common.tone3000"), Tab::Tone3000));
        }

        if (tabsInBar())
        {
            Fill(*b->tabs, Tight(tabs));
            return;
        }

        tabs.push_back(Stretch());

        if (b->tab == Tab::Tone3000)
        {
            auto brandLabel = std::make_shared<Text>(mTheme, Tr("common.poweredBy"), 11.0f);
            brandLabel->Colour(mTheme.TextMuted());
            auto logoClick = std::make_shared<BrandLogo>(mTheme, mIcons, "tone3000-logo", 98.0f, 15.0f, [this] {
                mSession.Commands().OpenUrl(guitarfx::links::kTone3000);
            });

            if (ResourceBrowserWidth() >= kNarrowBrowser)
            {
                tabs.push_back(Middle(FixedWidth(68, brandLabel)));
                tabs.push_back(HGap(6));
            }

            tabs.push_back(Middle(logoClick));
            tabs.push_back(HGap(12));
        }

        Fill(*b->tabs, Row(tabs));
    };
    b->fillBody = [this, b, isShort, tabsInBar] {
        if (b->tab == Tab::Library)
        {
            Fill(*b->body, b->libraryView);
        }
        else
        {
            Fill(*b->body, Col({b->controls, VGap(isShort() ? 6 : 10), Stretch(b->list, 1.0),
                                tabsInBar() ? VGap(0) : Ptr(b->pager)})); // else the end of the list
        }

        mSession.View().layout();
        mSession.View().refresh();
    };
    b->fillControls = [this, b, tone3000Controls] {
        if (b->tab != Tab::Tone3000)
        {
            return;
        }

        const float t3Height = b->t3AudioMode
                                   ? 30.0f + 8.0f + Tone3000AudioPanelHeight(*b->t3Audio)
                                   : (b->t3Favourites ? 30.0f : 36.0f * static_cast<float>(b->t3ControlRows) - 6.0f);
        Fill(*b->controls, FixedHeight(t3Height, tone3000Controls()));
        mSession.View().layout();
        mSession.View().refresh();
    };
    b->fillList = [this, b, tone3000List, tabsInBar] {
        if (b->tab != Tab::Tone3000)
        {
            return;
        }

        const auto listed = tone3000List();
        Fill(*b->list, VScroll(Pad(0, 0, 10, 0, tabsInBar() ? Col({listed, b->pager}) : listed)));
        mSession.View().layout();
        mSession.View().refresh();
    };
    b->fillFooter = [this, b, search, canListFavourites, tabsInBar] {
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
                    mTheme,
                    Tr("common.updated",
                       {{"when", DescribeTone3000ResultsAge(*b->t3FetchedAt, std::chrono::system_clock::now())}}),
                    11.0f);
                age->Colour(mTheme.TextMuted()).Fixed(true);
                pagerRow.push_back(Middle(age));
                pagerRow.push_back(HGap(8));
            }

            auto refresh = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
            refresh->Size(68, 28).Label(Tr("common.refresh"), 11.0f).Disabled(b->t3Loading);
            refresh->Tooltip(Tr("tone3000.fetchTheseResultsFromTone3000"));
            // Once the click is over: on a low page these are in the list, which the search rebuilds.
            const auto turnTo = [this, weak = b->self, search](int by, bool forceRefresh) {
                mSession.View().post([weak, search, by, forceRefresh] {
                    if (const auto st = weak.lock(); st && st->open && !st->t3Loading)
                    {
                        search(st->t3Page + by, forceRefresh);
                    }
                });
            };
            refresh->onClick = [turnTo] { turnTo(0, true); };
            pagerRow.push_back(refresh);
            pagerRow.push_back(Stretch());

            if (tabsInBar())
            {
                auto brandLabel = std::make_shared<Text>(mTheme, Tr("common.poweredBy"), 11.0f);
                brandLabel->Colour(mTheme.TextMuted()).Fixed(true);
                pagerRow.insert(pagerRow.end(),
                                {Middle(brandLabel), HGap(6),
                                 Middle(std::make_shared<BrandLogo>(
                                     mTheme, mIcons, "tone3000-logo", 98.0f, 15.0f,
                                     [this] { mSession.Commands().OpenUrl(guitarfx::links::kTone3000); })),
                                 HGap(12)});
            }

            if (!b->t3Tones.empty())
            {
                auto prev = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
                prev->Size(60, 28).Label(Tr("common.prev"), 11.0f).Disabled(b->t3Loading || b->t3Page <= 1);
                prev->onClick = [turnTo] { turnTo(-1, false); };
                auto next = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Ghost);
                next->Size(60, 28).Label(Tr("common.next"), 11.0f).Disabled(b->t3Loading || b->t3Page >= b->t3Pages);
                next->onClick = [turnTo] { turnTo(1, false); };
                const std::string pageLabel = b->t3Pages > 1
                                                  ? Tr("common.pageOf", {{"page", b->t3Page}, {"total", b->t3Pages}})
                                                  : Tr("common.page", {{"page", b->t3Page}});
                auto page = std::make_shared<Text>(mTheme, pageLabel, 11.0f);
                page->Colour(mTheme.TextSecondary()).Fixed(true);

                if (tabsInBar() || ResourceBrowserWidth() < kNarrowBrowser)
                {
                    // Shorter, on a phone.
                    prev = BarIcon("ui-chevron-left", Tr("common.prev"));
                    next = BarIcon("ui-chevron-right", Tr("common.next"));
                    page->Set(std::to_string(b->t3Page) + (b->t3Pages > 1 ? "/" + std::to_string(b->t3Pages) : ""));
                    prev->Disabled(b->t3Loading || b->t3Page <= 1);
                    prev->onClick = [turnTo] { turnTo(-1, false); };
                    next->Disabled(b->t3Loading || b->t3Page >= b->t3Pages);
                    next->onClick = [turnTo] { turnTo(1, false); };
                    pagerRow.insert(pagerRow.end(), {prev, HGap(4), Middle(page), HGap(4), next});
                }
                else
                {
                    pagerRow.insert(pagerRow.end(), {prev, HGap(6), Middle(page), HGap(6), next});
                }
            }

            Fill(*b->pager, FixedHeight(38, Pad(0, 8, 0, 0, Row(pagerRow))));
        }
        else
        {
            Fill(*b->pager, FixedHeight(0, std::make_shared<el::element>()));
        }

        // What a click and a double click do (.resource-browser-footer-hint).
        auto hint = std::make_shared<Text>(
            mTheme, b->onPick ? Tr("library.doubleClickAnItemTo") : Tr("library.selectAnItemToPreview"), 11.5f);
        hint->Colour(mTheme.TextSecondary());

        if (!tabsInBar())
        {
            row = {Middle(hint), HGap(12)};
        }

        // Cancel is the secondary button, OK the primary (.btn-secondary, .btn-primary).
        auto cancel = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        cancel->Size(64, 30).Label(Tr("common.cancel"), 11.5f);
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
            CloseOverlayLayer(b->layer);
        };
        auto ok = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
        ok->Size(44, 30)
            .Label(b->resourceType == "ir" ? Tr("common.useThisIr") : Tr("common.useThisModel"), 11.5f)
            .Disabled(!b->previewed);
        ok->onClick = [this, b] {
            if (b->onPick)
            {
                auto pick = b->onPick;
                const auto id = b->selectedId;
                CloseOverlayLayer(b->layer);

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
                const auto presetId = mState.activePresetId;
                const int index = b->index;
                mSession.Commands().CancelPreviewResource(nodeId, index, false);
                mSession.Tones().ImportTone3000(*b->t3HearingTone, *b->t3HearingModel, resourceType,
                                                resourceType == "ir" ? b->role.gear : std::string(),
                                                [this, alive = std::weak_ptr<bool>(mAlive), presetId, nodeId,
                                                 resourceType, index](const std::string& id, const std::string& error) {
                                                    if (!alive.lock())
                                                    {
                                                        return;
                                                    }

                                                    if (!error.empty())
                                                    {
                                                        ShowToast(Tr("library.couldNotImportTheModel"), error, true);
                                                    }
                                                    else if (mState.activePresetId == presetId && mState.activePreset &&
                                                             mState.activePreset->graph.FindNode(nodeId) != nullptr)
                                                    {
                                                        mSession.Commands().SetNodeResource(nodeId, resourceType, id,
                                                                                            index);
                                                    }
                                                });
                b->t3Hearing.clear();
                b->previewed = false;
                CloseOverlayLayer(b->layer);
                return;
            }

            // A file heard from a folder joins the library (in place), or picks the entry it is.
            if (b->previewed && b->selectedId.empty() && !b->selectedPath.empty() && b->libraryPane)
            {
                b->libraryPane->ConfirmFolderFile(b->selectedPath);
            }

            b->previewed = false;
            CloseOverlayLayer(b->layer);
        };
        row.push_back(cancel);
        row.push_back(HGap(8));
        row.push_back(ok);
        Fill(*b->footer, tabsInBar() ? Tight(row) : Row(row));
        mSession.View().layout();
        mSession.View().refresh();
    };

    // The engine's answers: a folder listed or picked, local index status/results, or library changes.
    b->subscriptions.push_back(mSession.Client().Subscribe(Topic::ResourceFolders, [this, b] {
        if (!mState.pickedResourceFolder.empty())
        {
            const auto path = mState.pickedResourceFolder;
            mSession.Client().MutableState().pickedResourceFolder.clear();
            b->tab = Tab::Library;
            b->fillTabs();
            b->fillBody();

            if (b->libraryPane)
            {
                b->libraryPane->HandleFolderPicked(path);
            }
        }

        if (b->libraryPane)
        {
            b->libraryPane->OnFoldersChanged();
        }
    }));
    const auto librarySignature = [this, b] {
        std::size_t hash = std::hash<std::string>{}(
            mState.appSettings.value(guitarfx::settings::kResourcesLibraryGroupPacks, nlohmann::json()).dump());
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

        mix(mState.appSettings.value(guitarfx::settings::kResourcesFavorites, nlohmann::json()).dump());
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

        if (b->libraryPane)
        {
            b->libraryPane->OnLibraryChanged();
        }

        if (b->tab == Tab::Tone3000 && b->fillList)
        {
            b->fillList();
        }
    }));
    // App settings (favourites, saved filters, folder roots, pack grouping) redraw the consolidated pane.
    const auto settingsSnap = [this] {
        return mState.appSettings.value(guitarfx::settings::kResourcesFavorites, nlohmann::json()).dump() + "|" +
               mState.appSettings.value(guitarfx::settings::kResourcesSavedFilters, nlohmann::json()).dump() + "|" +
               mState.appSettings.value(kRootsSetting, nlohmann::json()).dump() + "|" +
               mState.appSettings.value(kDefaultLocationsSetting, nlohmann::json()).dump() + "|" +
               mState.appSettings.value(guitarfx::settings::kResourcesLibraryGroupPacks, nlohmann::json()).dump();
    };
    b->subscriptions.push_back(mSession.Client().Subscribe(
        Topic::Session, [b, settingsSnap, last = std::make_shared<std::string>(settingsSnap())] {
            if (auto now = settingsSnap(); now != *last)
            {
                *last = std::move(now);

                if (b->libraryPane)
                {
                    b->libraryPane->OnSettingsChanged();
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
    b->fillBody();
    b->fillControls();
    b->fillList();
    b->fillFooter();

    // The chosen Library row brought into view once the dialog has its size.
    const auto showSelected = [](std::weak_ptr<Browser> weak) {
        if (const auto st = weak.lock(); st && st->tab == Tab::Library && st->libraryPane)
        {
            st->libraryPane->ScrollSelectedIntoView();
        }
    };
    b->showSelected = [showSelected, weak = std::weak_ptr<Browser>(state)] { showSelected(weak); };

    // A tone on the Tone 3000 tab with its models, as a click on it asks (models fetched before
    // are used again); a pack that cannot be listed tries content-hash recovery before leaving the
    // Library showing the model (the web UI's openSourceTone and fallBackToLibrary).
    auto openSourceImpl = std::make_shared<std::function<void(const t3::Tone&, const std::string&, bool)>>();
    *openSourceImpl = [this, showSelected, memory, openSourceImpl, weak = std::weak_ptr<Browser>(state)](
                          const t3::Tone& tone, const std::string& arch, bool allowHashFallback) {
        const auto st = weak.lock();

        if (!st || !st->fillTabs)
        {
            return;
        }

        const auto fallBack = [this, showSelected, weak](const std::string& reason) {
            const auto st = weak.lock();

            if (!st || !st->fillTabs)
            {
                return;
            }

            ShowToast(Tr("library.tone3000PackUnavailable"), Tr("library.showingTheModelInYour", {{"reason", reason}}),
                      false);
            st->tab = Tab::Library;

            if (st->libraryPane)
            {
                st->libraryPane->ResetFiltersIfEntryHidden(st->selectedId);
            }

            st->fillTabs();
            st->fillBody();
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
        st->fillBody();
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
            mSession.View().post([fallBack] { fallBack(Tr("tone3000.addATone3000ApiKey")); });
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

                        const auto reason = !error.empty() ? Tr("library.itsModelsCouldNotBe", {{"failure", error}})
                                                           : std::string(Tr("library.itHasNoModelsTo"));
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
                fallBack(!error.empty() ? Tr("library.itsModelsCouldNotBe", {{"failure", error}})
                                        : std::string(Tr("library.itHasNoModelsTo")));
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
        // The x, Esc and backdrop are Cancel, as in the web UI (cancelling any live Tone3000 preview too).
        if (!b->t3Hearing.empty())
        {
            mSession.Commands().CancelPreviewResource(b->nodeId, b->index, true);
            b->t3Hearing.clear();
            b->previewed = false;
        }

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
        CloseOverlayLayer(b->layer);
    };

    // The list is what this opens for: its search box waits for a tap.
    if (mKeyboard)
    {
        mKeyboard->OpenQuietly();
    }

    const auto name = title.empty() ? b->role.title : title;
    ShowPageDialog("resources", [this, b, isShort, tabsInBar, name, built = 0.0f, inBar = tabsInBar()]() mutable {
        // For another size, all of it again: the library's rail comes and goes, and the rows wrap.
        const float width = ResourceBrowserWidth();

        if (built > 0.0f && (built != width || inBar != tabsInBar()))
        {
            b->libraryView = b->libraryPane->Build(width);
            b->fillTabs();
            b->fillBody();
            b->fillControls();
            b->fillList();
            b->fillFooter();
        }

        built = width;
        inBar = tabsInBar();
        const float height = ViewSize().y;
        DialogParts parts{.title = name,
                          .footerLeft = b->footer,
                          .width = width,
                          .height = std::max(320.0f, height - (isShort() ? 16.0f : 40.0f)),
                          .padX = 16.0f,
                          .padY = 10.0f,
                          .stretch = true};

        if (inBar)
        {
            parts.padY = 6.0f;
            parts.body = b->body;
            parts.headerExtras = {FixedHeight(36, b->tabs)};
        }
        else
        {
            parts.body = Col({FixedHeight(38, b->tabs),
                              FixedHeight(1, Fill(mTheme.ModalRule(), std::make_shared<el::element>())),
                              VGap(isShort() ? 8 : 12), Stretch(b->body, 1.0)});
        }

        return parts;
    });
    NameOverlay(name, {});
    mOverlayCancel = cancel;
    b->layer = mOverlay;

    // The bars are free under a page, and a pedal is at any size: another preset, or this one without
    // the effect, has no slot for what is chosen here, nor for what Cancel would put back.
    if (!b->onPick)
    {
        b->subscriptions.push_back(
            mSession.Client().Subscribe(Topic::ActivePreset, [this, b, presetId = mState.activePresetId] {
                if (mState.activePresetId == presetId && mState.activePreset &&
                    mState.activePreset->graph.FindNode(b->nodeId) != nullptr)
                {
                    return;
                }

                b->previewed = false;
                b->pickedFrom = -1;
                mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), layer = b->layer] {
                    if (alive.lock())
                    {
                        CloseOverlayLayer(layer);
                    }
                });
            }));
    }

    showSelected(state);
    mOnOverlayClosed = [this, state, memory, openSourceImpl] {
        state->open = false;
        // Kept for the slot's next open; a list still on its way is asked for again then.
        memory->tab = state->tab == Tab::Tone3000 ? 1 : 0;

        if (state->libraryPane)
        {
            memory->libraryMemory = state->libraryPane->CaptureMemory();
            memory->category = memory->libraryMemory.category;
            memory->query = memory->libraryMemory.query;
            memory->arch = memory->libraryMemory.arch;
            memory->creator = memory->libraryMemory.creator;
            memory->tags = memory->libraryMemory.tags;
            memory->favouritesOnly = memory->libraryMemory.favouritesOnly;
            memory->openPacks = memory->libraryMemory.openPacks;
        }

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
            memory->folderFiles = (state->pickedFrom == kStepFolder && state->libraryPane)
                                      ? state->libraryPane->ListedFolderFiles()
                                      : std::vector<ResourceFolderListing::File>();
        }

        if (state->libraryPane)
        {
            state->libraryPane->Close();
            state->libraryPane.reset();
        }

        state->libraryView.reset();
        mSession.Tones().RemoveListener(state->toneListener);
        state->subscriptions.clear();
        state->thumbnailFor = nullptr;
        state->thumbnails.reset();
        state->fillTabs = state->fillBody = state->fillControls = state->fillList = state->fillFooter = nullptr;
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
    const auto activePresetId = mState.activePresetId;

    if (!step.fetchToneId.empty())
    {
        memory->stepping = true;
        const auto listed = ListedArch(resourceType, memory->t3Arch);
        mSession.Tones().Tone3000Models(
            step.fetchToneId, listed,
            [this, alive, memory, activePresetId, nodeId, resourceType, resourceIndex, delta, listed,
             toneId = step.fetchToneId](const std::vector<t3::Model>& models, const std::string& error) {
                memory->stepping = false;

                if (!alive.lock())
                {
                    return;
                }

                if (!error.empty())
                {
                    ShowToast(Tr("library.couldNotListTheTones"), error, true);
                    return;
                }

                memory->RememberModels(toneId, listed, models);

                if (mState.activePresetId == activePresetId)
                {
                    StepSlotResource(nodeId, resourceType, resourceIndex, delta);
                }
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
        [this, alive, memory, activePresetId, nodeId, resourceType, resourceIndex](const std::string& id,
                                                                                   const std::string& error) {
            memory->stepping = false;

            if (!alive.lock())
            {
                return;
            }

            if (!error.empty())
            {
                ShowToast(Tr("library.couldNotImportTheModel"), error, true);
                return;
            }

            if (mState.activePresetId == activePresetId && mState.activePreset &&
                mState.activePreset->graph.FindNode(nodeId) != nullptr)
            {
                mSession.Commands().SetNodeResource(nodeId, resourceType, id, resourceIndex);
            }
        });
}
} // namespace nanoq::ui
