// The Tones page: Soundshed's tone sharing, as the web UI's Tones tab
// (ui-components/panels/sharing-panel.html, css/tone-sharing.css, css/compact/panels.css): the
// account and the sections (Presets, Packs, Installed, My Content) in the side list, with Create
// Pack, the Cards / List switch and a help card (chips across the top at the compact size); a
// search with a tag filter; then the tones, as cards or as rows - the latest packs in a strip that
// scrolls sideways over the community presets - each with Preview, Install and Share, a pack with
// Open for its presets. The search runs as it is typed (250 ms after the last key). Installed lists
// what this profile has installed, each with a way to remove it; My Content, the account's own
// presets and packs, with their moderation state and a way to delete them. A tone a link opened
// the page on sits over the rest. The account is one dialog: signing in, then the profile.
// Previews, a pack's own view and links are TonePreview.cpp's.
//
// The requests, the account, previewing and installing are the shared ToneService's
// (core/src/uiclient/ToneService.h); both fetch the Tone3000 models a preset names from Soundshed's
// relay first. Publishing, and making packs, are Soundshed Guitar's: Publish and Create Pack say so
// (SectionNav.cpp).

#include "config/AppConfig.generated.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"
#include "ui/shell/FrameParts.h"

#include "ui/library/ModelsIrsPage.h"
#include "ui/library/ToneCard.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"

#include <elements/support/text_utils.hpp>

#include <algorithm>
#include <ctime>
#include <utility>

namespace nanoq::ui
{
namespace tones = guitarfx::uiclient::tones;

using namespace tone_cards;

namespace
{
/// A section's heading (.tone-sharing-row-title): small capitals.
Ptr SectionTitle(const Theme& theme, const std::string& text)
{
    auto t = std::make_shared<Text>(theme, Upper(text), 10.0f, Weight::SemiBold);
    t->AccessHeading(2); // a section title, to a screen reader
    t->Colour(theme.TextSecondary());
    return FixedHeight(26, Pad(2, 10, 0, 2, t));
}
} // namespace

std::string Shell::TonesPageSignature() const
{
    const auto section = ResolveTonesSection(mTonesSection);
    const std::string head = std::to_string(static_cast<int>(section)) +
                             (TonesSectionOn(TonesSection::Community) ? "c" : "") +
                             (TonesSectionOn(TonesSection::Tone3000) ? "t" : "") + (mWide ? "w" : "n") + "#";

    if (section == TonesSection::Local)
    {
        return head + TonesLocalSignature();
    }

    if (section == TonesSection::Tone3000)
    {
        return head + TonesTone3000Signature();
    }

    if (section == TonesSection::ModelsIrs)
    {
        // The page refills its own regions (ModelsIrsPage.h): its signature holds only what the
        // whole of it is built again for.
        return head + ModelsIrsPage::Signature(*this);
    }

    const auto& service = mSession.Tones();
    std::string s = head + std::to_string(static_cast<int>(mTonesTab)) + "|" + mTonesQuery + "|" + mTonesTag + "|" +
                    std::to_string(mTonesPage) + "|" + (mTonesMore ? "m" : "") + (mTonesLoading ? "l" : "") + "|" +
                    mTonesError + "|" + std::to_string(mToneItems.size()) + "/" + std::to_string(mTonePacks.size()) +
                    "/" + std::to_string(mToneHomeRows.size()) + "/" + std::to_string(mToneMine.size()) + "/" +
                    std::to_string(mToneMinePacks.size()) + (mTonesList ? "L" : "") + (mWide ? "W" : "") + "|" +
                    (service.Account() ? service.Account()->Label() : std::string()) +
                    (service.HasSession() ? "s" : "") + "|" + std::to_string(static_cast<int>(ViewSize().x / 32.0f)) +
                    "|" + (mTonesShared ? mTonesShared->id : std::string()) + "|" + service.PreviewItemId() +
                    (service.IsPreviewLoading() ? "l" : "");

    // A card's Install button follows its install.
    for (const auto& entry : tones::InstalledEntries(mState.appSettings))
    {
        s += "|i" + entry.id;
    }

    for (const auto& [id, install] : mState.toneInstalls)
    {
        s += "|t" + id + std::to_string(static_cast<int>(install.status));
    }

    const auto downloading = [&](const std::vector<tones::Tone>& list) {
        for (const auto& tone : list)
        {
            if (service.IsDownloading(tones::EntryIdFor(tone)))
            {
                s += "|d" + tone.id;
            }
        }
    };

    for (const auto* list : {&mToneItems, &mTonePacks, &mToneMine, &mToneMinePacks})
    {
        downloading(*list);
    }

    for (const auto& row : mToneHomeRows)
    {
        downloading(row.tones);
    }

    return s;
}

std::shared_ptr<artist::image> Shell::RemoteImage(const std::string& url)
{
    if (url.empty())
    {
        return nullptr;
    }

    return mRemoteImages.Find(url, mSession.Tones().Image(url));
}

void Shell::LoadTones(bool more)
{
    auto& service = mSession.Tones();
    const int generation = ++mTonesGeneration;
    mTonesLoading = true;
    mTonesLoaded = true;
    mTonesError.clear();

    if (!more)
    {
        mTonesPage = 1;
        mTonesScroll.reset(); // a new list starts at its top; Load More stays where it was
    }

    const auto failed = [this, generation](const tones::Response& response) {
        if (generation != mTonesGeneration)
        {
            return false;
        }

        mTonesLoading = false;

        if (!response.ok)
        {
            mTonesError = Tr("common.loadFailed",
                             {{"message", (response.error.empty() ? std::string(Tr("toneSharing.couldNotBeReached"))
                                                                  : response.error)}});
            Mark(kPage);
            return true;
        }

        return false;
    };

    switch (mTonesTab)
    {
    case TonesTab::Presets: {
        const bool home = !more && mTonesQuery.empty() && mTonesTag.empty();

        if (!more)
        {
            mToneItems.clear();
            mToneHomeRows.clear();
        }

        if (home)
        {
            // The featured page's pack rows, each a strip over the presets, as the web's
            // featuredPackRows: its preset rows are left out, as Presets lists those itself.
            service.Get("/home", [this, generation](const tones::Response& response) {
                if (generation != mTonesGeneration || !response.ok)
                {
                    return;
                }

                mToneHomeRows.clear();

                for (auto row : tones::ParseHome(response.data))
                {
                    std::erase_if(row.tones, [](const tones::Tone& t) { return !t.IsPack(); });

                    if (!row.tones.empty())
                    {
                        mToneHomeRows.push_back(std::move(row));
                    }
                }

                Mark(kPage);
            });
        }

        const int page = more ? mTonesPage + 1 : 1;
        service.Get(tones::ItemsPath(page, mTonesQuery, mTonesTag),
                    [this, generation, page, failed](const tones::Response& response) {
                        if (failed(response) || generation != mTonesGeneration)
                        {
                            return;
                        }

                        const auto items = tones::ParseItems(response.data);
                        mToneItems.insert(mToneItems.end(), items.begin(), items.end());
                        mTonesPage = page;
                        mTonesMore = static_cast<int>(items.size()) >= tones::kItemsPageSize;
                        Mark(kPage);
                    });
        break;
    }
    case TonesTab::Packs: {
        // The page shown changes when the step's packs arrive: a failed Next stays on the page
        // whose packs are on screen.
        const int page = std::max(1, mTonesPage + (more ? std::exchange(mTonesPackStep, 0) : 0));
        service.Get(tones::PacksPath(page), [this, generation, page, failed](const tones::Response& response) {
            if (failed(response) || generation != mTonesGeneration)
            {
                return;
            }

            if (page != mTonesPage)
            {
                mTonesPage = page;
                mTonesScroll.reset(); // another page, from its top
            }

            mTonePacks = tones::ParsePacks(response.data);
            mTonesMore = static_cast<int>(mTonePacks.size()) >= tones::kPacksPageSize;
            Mark(kPage);
        });
        break;
    }
    case TonesTab::Installed:
        mTonesLoading = false; // read from the settings, not the service
        break;
    case TonesTab::Mine: {
        mToneMine.clear();
        mToneMinePacks.clear();
        mTonesMore = false;

        if (!service.HasSession())
        {
            mTonesLoading = false;
            break;
        }

        // Both lists, as the web UI's loadMine: the page is done when both have answered.
        auto pending = std::make_shared<int>(2);
        const auto answered = [this, generation, pending, failed](const tones::Response& response,
                                                                  std::vector<tones::Tone>& into, bool packs) {
            if (generation != mTonesGeneration)
            {
                return;
            }

            if (response.ok)
            {
                into = packs ? tones::ParsePacks(response.data) : tones::ParseItems(response.data);
            }
            else
            {
                failed(response);
            }

            mTonesLoading = --*pending > 0 && mTonesError.empty();
            Mark(kPage);
        };
        service.Get(tones::kMyItemsPath, [answered, this](const tones::Response& r) { answered(r, mToneMine, false); });
        service.Get(tones::kMyPacksPath,
                    [answered, this](const tones::Response& r) { answered(r, mToneMinePacks, true); });
        break;
    }
    }
}

Ptr Shell::BuildTonesCommunity()
{
    auto& service = mSession.Tones();

    if (!mTonesLoaded && !mTonesLoading)
    {
        service.RefreshAccount();
        LoadTones(false);
    }

    // Cards or List, as last chosen here or in Soundshed Guitar (they share the setting).
    if (!mTonesListRead && mState.appSettings.is_object())
    {
        mTonesListRead = true;
        const auto layout = mState.appSettings.find(guitarfx::settings::kToneSharingFeedLayout);
        mTonesList = layout != mState.appSettings.end() && layout->is_string() && *layout == "list";
    }

    // The search keeps its focus while the page is rebuilt round it (results arriving).
    if (mTonesSearchBox && mTonesSearchBox->is_focus() && mTonesSearchElement)
    {
        mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), box = std::weak_ptr(mTonesSearchBox)] {
            const auto field = box.lock();

            if (alive.lock() && field && field == mTonesSearchBox)
            {
                FocusInView(mSession.View(), *field);
            }
        });
    }

    // The side list takes 245 px in the full layout.
    const float stageWidth = StageWidth() - (mWide ? 245.0f : 0.0f);
    const float contentWidth = stageWidth - (mWide ? 14.0f : metrics::kPagePad) - 14.0f - 14.0f; // margins, scroll bar
    auto image = [this](const std::string& url) { return RemoteImage(url); };
    // A pack card at the compact size is 150 px, as the web UI's compact rule (panels.css): at
    // 206 the packs row took most of an 800x480 stage and the community presets barely showed.
    const float compactPackHeight = mWide ? kPackCardHeight : 150.0f;

    // ── The sections: the account, the tabs, Create Pack, Cards / List and the help card ──
    const auto& account = service.Account();
    SectionNav nav;
    nav.account = account ? account->Label() : std::string(service.HasSession() ? "Soundshed" : Tr("common.signIn"));
    nav.onAccount = [this](el::rect anchor) { OpenToneAccount(anchor); };

    for (const auto& [label, which] :
         {std::pair{Tr("common.presets"), TonesTab::Presets}, std::pair{Tr("common.packs"), TonesTab::Packs},
          std::pair{Tr("common.installed"), TonesTab::Installed}, std::pair{Tr("common.myContent"), TonesTab::Mine}})
    {
        nav.items.push_back({label, mTonesTab == which, [this, which] {
                                 if (mTonesTab == which)
                                 {
                                     return;
                                 }

                                 mTonesTab = which;
                                 mTonesPage = 1;
                                 LoadTones(false);
                                 Mark(kPage);
                             }});
    }

    const auto createPack = [this](float width) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        b->Size(width, 26).Label(Tr("common.createPack2"), 12.0f);
        b->Ink(mTheme.TextSecondary());
        b->onClick = [this] { OpenPackFlow(); };
        return b;
    };
    const auto layout = [this](float segment) {
        auto s = std::make_shared<Segmented>(mTheme, std::vector<std::string>{Tr("common.cards"), Tr("common.list")},
                                             segment);
        s->AccessName(Tr("library.view2"));
        s->Select(mTonesList ? 1 : 0);
        s->onSelect = [this](int index) {
            mTonesList = index == 1;
            mTonesListRead = true;
            mSession.Commands().SetSetting(guitarfx::settings::kToneSharingFeedLayout, mTonesList ? "list" : "cards");
            mEffectSignature.clear();
            Mark(kPage);
        };
        return s;
    };
    nav.tools = {FixedHeight(26, createPack(208.0f)), layout(104.0f)};
    nav.compactTools = {FixedWidth(110, Middle(createPack(110.0f))), FixedWidth(112, Middle(layout(56.0f)))};
    nav.compactToolsWidth = 110.0f + 112.0f;
    nav.top = 12.0f; // under the section strip
    nav.help = Tr("common.shareAPresetIn3");

    std::vector<Ptr> body;

    // ── The search: words, a tag, and Clear (Presets only, as the web UI) ──
    if (mTonesTab == TonesTab::Presets)
    {
        if (!mTonesSearchBox)
        {
            auto [element, box] = el::input_box(Tr("common.nameDescriptionCreatorOrTag"), Font(Weight::Regular), 1.0f);
            mTonesSearchBox = box;
            mTonesSearchElement = el::share(std::move(element));
            mTonesSearchBox->on_enter = [this](std::string_view text) {
                mTonesSearchPending = false;
                mTonesTyped = std::string(text);
                mTonesQuery = mTonesTyped;
                LoadTones(false);
                Mark(kPage);
                return true;
            };
            // As it is typed: 250 ms after the last key (TickToneSearch).
            mTonesSearchBox->on_text = [this](std::string_view text) {
                mTonesTyped = std::string(text);
                mTonesSearchPending = true;
                mTonesSearchDue = std::chrono::steady_clock::now() + std::chrono::milliseconds(250);
            };
        }

        auto tag = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        tag->Size(120, 30).Label(mTonesTag.empty() ? std::string(Tr("common.allTags")) : mTonesTag, 11.0f).Caret(true);
        tag->onClick = [this, t = tag.get()] {
            std::vector<MenuItem> items{{Tr("common.allTags"), mTonesTag.empty(), false, [this] {
                                             mTonesTag.clear();
                                             LoadTones(false);
                                             Mark(kPage);
                                         }}};

            for (const auto& name : tones::StandardTags())
            {
                items.push_back({name, mTonesTag == name, false, [this, name] {
                                     mTonesTag = name;
                                     LoadTones(false);
                                     Mark(kPage);
                                 }});
            }

            OpenDropdown(t->Bounds(), std::move(items), 160.0f);
        };
        auto clear = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        clear->Size(56, 30).Label(Tr("common.clear"), 11.0f).Disabled(mTonesQuery.empty() && mTonesTag.empty());
        clear->onClick = [this] {
            mTonesQuery.clear();
            mTonesTyped.clear();
            mTonesSearchPending = false;
            mTonesTag.clear();

            if (mTonesSearchBox)
            {
                mTonesSearchBox->set_text("");
            }

            LoadTones(false);
            Mark(kPage);
        };
        // The field gives way down to 120 px so All tags and Clear stay in view at 640 wide (its
        // own minimum is its hint's width).
        body.push_back(
            FixedHeight(30, Row({WidthRange(120.0f, el::full_extent, FramedField(mTheme, mTonesSearchElement)), HGap(8),
                                 tag, HGap(6), clear})));
        body.push_back(VGap(4));
    }

    // A card's actions: Open (a pack) or Preview (Stop while it plays), Install (Installed once it
    // is), Share.
    auto actionsFor = [this, &service](const tones::Tone& tone) {
        std::vector<ToneCard::Action> actions;

        if (tone.IsPack())
        {
            actions.push_back({"ui-eye", false, true, {}, [this, tone] { OpenPackDetail(tone); }});
        }
        else
        {
            actions.push_back({"ui-eye", false, true, {}, [this, tone] { OpenCommunityPresetDetail(tone); }});

            if (service.PreviewItemId() == tone.id && service.IsPreviewLoading())
            {
                actions.push_back({"", false, false, Tr("common.loading2"), {}});
            }
            else if (service.PreviewItemId() == tone.id)
            {
                actions.push_back({"ui-stop", true, true, {}, [this] { mSession.Tones().StopPreview(); }});
            }
            else
            {
                actions.push_back({"ui-play", false, true, {}, [this, tone] { PreviewToneWithConfirm(tone); }});
            }
        }

        const auto entryId = tones::EntryIdFor(tone);
        const bool installed = tones::FindInstalled(mState.appSettings, entryId).has_value();
        const bool busy = service.IsDownloading(entryId) || (mState.toneInstalls.count(entryId) > 0 &&
                                                             mState.toneInstalls.at(entryId).status ==
                                                                 guitarfx::uiclient::ToneInstall::Status::Installing);

        if (busy)
        {
            actions.push_back({"", false, false, Tr("common.installing"), {}});
        }
        else if (installed)
        {
            actions.push_back({"", false, false, Tr("common.installed"), {}});
        }
        else
        {
            actions.push_back({"ui-download", true, true, {}, [this, tone] { mSession.Tones().Install(tone); }});
        }

        actions.push_back({"ui-share", false, true, {}, [this, tone] { ShareTone(tone); }});

        // The account's own, in My Content: Edit a pack, or delete a preset/pack from tone sharing.
        if (mTonesTab == TonesTab::Mine)
        {
            if (tone.IsPack())
            {
                actions.push_back({"ui-edit", false, true, {}, [this, id = tone.id] { OpenPackFlow(id); }});
            }

            actions.push_back({"ui-trash", false, true, {}, [this, tone] { DeleteMyTone(tone); }});
        }

        return actions;
    };

    auto grid = [&](const std::vector<tones::Tone>& list, float minWidth, float height) {
        // The List layout: a row each, the width of the page.
        if (mTonesList)
        {
            std::vector<Ptr> rows;

            for (const auto& tone : list)
            {
                auto card = std::make_shared<ToneCard>(mTheme, mIcons, tone, image, contentWidth, 32.0f);
                card->row = true;
                card->actions = actionsFor(tone);

                if (!tone.IsPack())
                {
                    card->onOpen = [this, tone] { OpenCommunityPresetDetail(tone); };
                }

                if (!rows.empty())
                {
                    rows.push_back(VGap(5));
                }

                rows.push_back(card);
            }

            return Col(rows);
        }

        const int columns = std::max(1, static_cast<int>((contentWidth + kCardGap) / (minWidth + kCardGap)));
        const float width = (contentWidth - static_cast<float>(columns - 1) * kCardGap) / static_cast<float>(columns);
        std::vector<Ptr> rows;

        for (std::size_t i = 0; i < list.size(); i += static_cast<std::size_t>(columns))
        {
            std::vector<Ptr> row;

            for (std::size_t j = i; j < std::min(list.size(), i + static_cast<std::size_t>(columns)); ++j)
            {
                auto card = std::make_shared<ToneCard>(mTheme, mIcons, list[j], image, width, height);
                card->actions = actionsFor(list[j]);

                if (!list[j].IsPack())
                {
                    card->onOpen = [this, tone = list[j]] { OpenCommunityPresetDetail(tone); };
                }

                if (!row.empty())
                {
                    row.push_back(HGap(kCardGap));
                }

                row.push_back(card);
            }

            row.push_back(Stretch());

            if (!rows.empty())
            {
                rows.push_back(VGap(kCardGap));
            }

            rows.push_back(FixedHeight(height, Row(row)));
        }

        return Col(rows);
    };

    auto message = [this](const std::string& text) {
        auto t = std::make_shared<Text>(mTheme, text, 12.0f);
        t->Colour(mTheme.TextMuted()).Alignment(Text::Align::Centre);
        return FixedHeight(60, t);
    };

    if (!mTonesError.empty())
    {
        body.push_back(message(mTonesError));
    }

    switch (mTonesTab)
    {
    case TonesTab::Presets: {
        // The tone a link opened the page on, over the rest until it is put away.
        if (mTonesShared)
        {
            // As the web's active filter: what is shown, and Clear Filter.
            auto close = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            close->Size(84, 24).Label(Tr("common.clearFilter"), 10.5f);
            close->onClick = [this] {
                mTonesShared.reset();
                Mark(kPage);
            };
            auto filtered = std::make_shared<Text>(mTheme, Tr("common.filteredToASharedTone"), 11.0f);
            filtered->Colour(mTheme.TextSecondary());
            body.push_back(FixedHeight(30, Row({Middle(filtered), Stretch(), Pad(0, 4, 0, 2, close)})));
            body.push_back(grid({*mTonesShared}, kPresetCardMin, kPresetCardHeight));
        }

        const bool searching = !mTonesQuery.empty() || !mTonesTag.empty();

        // Each of /home's pack rows a strip under its own title; a search shows only results.
        for (const auto& homeRow : searching ? std::vector<tones::HomeRow>{} : mToneHomeRows)
        {
            body.push_back(
                SectionTitle(mTheme, homeRow.title.empty() ? std::string(Tr("common.latestPacks")) : homeRow.title));
            std::vector<Ptr> strip;

            // As rows, the strip is a line of wide bars.
            const float packWidth = mTonesList ? 320.0f : kPackCardWidth;
            const float packHeight = mTonesList ? 32.0f : compactPackHeight;

            for (const auto& pack : homeRow.tones)
            {
                auto card = std::make_shared<ToneCard>(mTheme, mIcons, pack, image, packWidth, packHeight);
                card->row = mTonesList;
                card->actions = actionsFor(pack);

                if (!strip.empty())
                {
                    strip.push_back(HGap(kCardGap));
                }

                strip.push_back(card);
            }

            const float stripWidth = static_cast<float>(homeRow.tones.size()) * (packWidth + kCardGap);
            body.push_back(FixedHeight(packHeight + 14.0f, HScroll(FixedWidth(stripWidth, Row(strip)))));
        }

        // The web's texts: what is being fetched, a search with nothing, a service with nothing.
        if (mToneItems.empty())
        {
            if (mTonesLoading)
            {
                body.push_back(message(searching ? Tr("common.searching2") : Tr("common.loading2")));
            }
            else if (mTonesError.empty())
            {
                body.push_back(message(searching ? tones::NoMatchText(mTonesQuery, mTonesTag)
                                                 : std::string(Tr("library.noContentYetPublishThe"))));
            }
        }
        else
        {
            body.push_back(
                SectionTitle(mTheme, searching ? Tr("common.searchResults") : Tr("common.communityPresets")));
            body.push_back(grid(mToneItems, kPresetCardMin, kPresetCardHeight));

            // Load More, and how many are loaded (the web's feed footer).
            auto loadMore = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            loadMore->Size(110, 30).Label(mTonesLoading ? Tr("common.loading2") : Tr("common.loadMore"), 11.0f);
            loadMore->Disabled(mTonesLoading || !mTonesMore);
            loadMore->onClick = [this] {
                LoadTones(true);
                Mark(kPage);
            };
            auto loaded = std::make_shared<Text>(mTheme, tones::LoadedText(mToneItems.size(), mTonesMore), 11.0f);
            loaded->Colour(mTheme.TextMuted()).Fixed(true);
            body.push_back(VGap(10));
            body.push_back(FixedHeight(30, Row({Stretch(), loadMore, HGap(12), Middle(loaded), Stretch()})));
        }

        break;
    }
    case TonesTab::Packs: {
        body.push_back(SectionTitle(mTheme, Tr("common.latestPacks")));

        if (mTonePacks.empty())
        {
            body.push_back(message(mTonesLoading ? Tr("common.loading2") : Tr("library.noContentYetPublishThe")));
        }
        else
        {
            body.push_back(grid(mTonePacks, kPackCardWidth, compactPackHeight));
        }

        auto step = [this](const char* label, int delta, bool enabled) {
            auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
            b->Size(80, 28).Label(label, 11.0f).Disabled(!enabled);
            b->onClick = [this, delta] {
                mTonesPackStep = delta;
                LoadTones(true);
                Mark(kPage);
            };
            return b;
        };
        auto pageText = std::make_shared<Text>(
            mTheme,
            Tr("common.page2", {{"page", mTonesPage}, {"totalPages", (mTonesMore ? "" : " \xC2\xB7 end of results")}}),
            11.0f);
        pageText->Colour(mTheme.TextMuted()).Fixed(true);
        body.push_back(VGap(12));
        body.push_back(FixedHeight(28, Row({Stretch(), step(Tr("common.previous"), -1, mTonesPage > 1), HGap(8),
                                            step(Tr("common.next"), 1, mTonesMore), HGap(12), pageText, Stretch()})));
        break;
    }
    case TonesTab::Installed: {
        // As tall as the web's pack cards (.tone-sharing-pack-hero, 210 px; 150 at the compact size).
        const float kInstalledHeight = compactPackHeight;
        const auto entries = tones::InstalledEntries(mState.appSettings);

        if (entries.empty())
        {
            body.push_back(
                EmptyState(Tr("library.noInstalledPacksYet"), Tr("library.installAPresetOrPack"), PageRoom()));
            break;
        }

        body.push_back(SectionTitle(mTheme, Tr("common.installedPacks")));

        std::vector<tones::Tone> list;
        std::vector<std::vector<std::string>> details;

        for (const auto& entry : entries)
        {
            tones::Tone tone;
            tone.id = entry.id;
            tone.title = entry.title;
            list.push_back(tone);
            std::string when = entry.importedAt.substr(0, 10);
            const auto source = entry.source == "toneSharingApi" ? std::string(Tr("common.toneSharing")) : entry.source;
            const auto presets = entry.presetIds.size();
            details.push_back({source + (when.empty() ? "" : " \xC2\xB7 " + when),
                               Tr("mixer.presets", {{"count", presets}}) + " \xC2\xB7 " +
                                   Tr("toneSharing.resourceCount", {{"count", entry.resourceCount}})});
        }

        const int columns = std::max(1, static_cast<int>((contentWidth + kCardGap) / (kPackCardWidth + kCardGap)));
        const float width = (contentWidth - static_cast<float>(columns - 1) * kCardGap) / static_cast<float>(columns);
        std::vector<Ptr> rows;

        for (std::size_t i = 0; i < list.size(); i += static_cast<std::size_t>(columns))
        {
            std::vector<Ptr> row;

            for (std::size_t j = i; j < std::min(list.size(), i + static_cast<std::size_t>(columns)); ++j)
            {
                auto card = std::make_shared<ToneCard>(mTheme, mIcons, list[j], nullptr, width, kInstalledHeight);
                card->lines = details[j];
                const auto id = list[j].id, title = list[j].title;
                card->actions.push_back({"ui-trash", false, true, {}, [this, id, title] {
                                             OpenConfirm(Tr("library.remove", {{"title", title}}),
                                                         Tr("library.itsPresetsAreDeletedAnd"), Tr("common.remove"),
                                                         [this, id] { mSession.Tones().Remove(id); });
                                         }});

                if (!row.empty())
                {
                    row.push_back(HGap(kCardGap));
                }

                row.push_back(card);
            }

            row.push_back(Stretch());

            if (!rows.empty())
            {
                rows.push_back(VGap(kCardGap));
            }

            rows.push_back(FixedHeight(kInstalledHeight, Row(row)));
        }

        body.push_back(Col(rows));
        break;
    }
    case TonesTab::Mine: {
        if (!service.HasSession())
        {
            body.push_back(EmptyState(Tr("toneSharing.signInToViewYour"), Tr("library.signInIsAtThe"), PageRoom()));
            break;
        }

        // Nothing published at all: one message, not one per row.
        if (!mTonesLoading && mToneMine.empty() && mToneMinePacks.empty())
        {
            auto publish = std::make_shared<IconButton>(mTheme, mIcons, "ui-share", IconButton::Look::Accent);
            publish->Size(136, 30).IconSize(13).Label(Tr("common.publishPreset"), 11.0f);
            publish->onClick = [this] { OpenPublishPresetFlow(); };
            const float room = PageRoom();
            body.push_back(
                EmptyState(Tr("library.nothingPublishedYet"), Tr("library.publishYourActivePresetOr"), room - 40.0f));
            body.push_back(FixedHeight(30, Row({Stretch(), publish, Stretch()})));
            break;
        }

        // What the account has published, as the web UI's two rows.
        const auto section = [&](const char* title, const std::vector<tones::Tone>& list, bool packs) {
            body.push_back(SectionTitle(mTheme, title));

            if (list.empty())
            {
                body.push_back(message(mTonesLoading ? Tr("common.loading2") : Tr("library.nothingPublishedYet2")));
            }
            else
            {
                body.push_back(packs ? grid(list, kPackCardWidth, compactPackHeight)
                                     : grid(list, kPresetCardMin, kPresetCardHeight));
            }
        };
        section(Tr("toneSharing.myPresetsOnToneSharing"), mToneMine, false);
        section(Tr("toneSharing.myPacksOnToneSharing"), mToneMinePacks, true);
        auto publish = std::make_shared<IconButton>(mTheme, mIcons, "ui-share", IconButton::Look::Accent);
        publish->Size(136, 30).IconSize(13).Label(Tr("common.publishPreset"), 11.0f);
        publish->onClick = [this] { OpenPublishPresetFlow(); };
        body.push_back(VGap(12));
        body.push_back(FixedHeight(30, Row({Stretch(), publish, Stretch()})));
        break;
    }
    }

    body.push_back(VGap(16));
    auto content = AnchoredVScroll(
        Pad(mWide ? 14.0f : metrics::kPagePad, mWide ? 12.0f : metrics::kPagePadTop, 14, 0, Col(body)), mTonesScroll);
    return WithSectionNav(std::move(nav), content);
}

void Shell::OpenToneAccount(el::rect)
{
    // The web's Account dialog (tone-sharing-signin-modal.html, account.ts): signed out, an email
    // and the code it is sent; signed in, the creator name and bio, saved to the profile.
    auto& service = mSession.Tones();
    const auto& account = service.Account();
    const bool signedIn = account.has_value() || service.HasSession();

    const auto label = [this](const char* text) {
        auto l = std::make_shared<Text>(mTheme, text, 12.0f);
        l->Colour(mTheme.TextSecondary());
        return FixedHeight(22, l);
    };
    const auto field = [this](const std::string& placeholder, const std::string& text) {
        auto [element, box] = el::input_box(placeholder, Font(Weight::Regular), 1.0f);
        box->set_text(text);
        return std::pair{el::share(std::move(element)), box};
    };
    auto status =
        std::make_shared<Text>(mTheme,
                               account ? Tr("common.signedInAs", {{"email", account->email}})
                                       : std::string(signedIn ? Tr("common.signedIn") : Tr("common.signedOut")),
                               12.0f);
    status->Colour(mTheme.TextSecondary());
    std::vector<Ptr> rows{FixedHeight(26, status), VGap(6)};
    std::vector<Ptr> actions;

    // The dialog's own fields and buttons are held weakly by its handlers, so closing it frees them.
    using Weak = std::weak_ptr<el::basic_input_box>;
    const auto read = [](const Weak& weak) {
        const auto box = weak.lock();
        return box ? box->get_utf8() : std::string();
    };

    auto closed = std::make_shared<bool>(false);

    if (!signedIn)
    {
        auto [emailElement, email] = field("you@example.com", "");
        auto [codeElement, code] = field(Tr("app.enterCodeFromEmail"), "");
        rows.insert(rows.end(), {label(Tr("common.email")), FixedHeight(36, emailElement), VGap(8),
                                 label(Tr("app.oneTimeCode")), FixedHeight(36, codeElement)});
        auto verify = DialogButton(Tr("common.signIn"), {}, true);
        auto send = DialogButton(Tr("common.sendCode"), {}, false);
        verify->Enabled(false);
        const std::weak_ptr<Button> weakSend = send, weakVerify = verify;
        auto sending = std::make_shared<bool>(false);
        auto verifying = std::make_shared<bool>(false);
        auto codeSent = std::make_shared<bool>(false);
        send->OnClick([this, alive = std::weak_ptr<bool>(mAlive), closed, sending, verifying, codeSent, read,
                       email = Weak(email), status, weakSend, weakVerify] {
            if (*sending || *verifying)
            {
                return;
            }

            const auto address = read(email);

            if (address.find('@') == std::string::npos)
            {
                status->Set(Tr("toneSharing.enterAnEmailAddress"));
                mSession.View().refresh();
                return;
            }

            *sending = true;

            if (const auto sendButton = weakSend.lock())
            {
                sendButton->Enabled(false);
            }

            status->Set(Tr("common.sendingCode"));
            mSession.View().refresh();
            mSession.Tones().RequestCode(address, [this, alive, closed, sending, codeSent, status, weakSend,
                                                   weakVerify](const tones::Response& r) {
                *sending = false;

                if (!alive.lock() || *closed)
                {
                    return;
                }

                status->Set(r.ok ? Tr("toneSharing.codeSentCheckYourEmail")
                                 : Tr("toneSharing.sendCodeFailed", {{"message", r.error}}));
                const auto sendButton = weakSend.lock();
                const auto verifyButton = weakVerify.lock();

                if (sendButton)
                {
                    sendButton->Enabled(true);

                    if (r.ok)
                    {
                        sendButton->Set(Tr("common.reSendCode"));
                    }
                }

                if (r.ok)
                {
                    *codeSent = true;

                    if (verifyButton)
                    {
                        verifyButton->Enabled(true);
                    }
                }

                mSession.View().refresh();
            });
        });
        auto signIn = [this, alive = std::weak_ptr<bool>(mAlive), closed, verifying, codeSent, read,
                       email = Weak(email), code = Weak(code), status, weakSend, weakVerify] {
            if (*verifying)
            {
                return;
            }

            const auto address = read(email), entered = read(code);

            if (address.empty() || entered.empty())
            {
                status->Set(Tr("toneSharing.enterEmailAndCode"));
                mSession.View().refresh();
                return;
            }

            *verifying = true;

            if (const auto verifyButton = weakVerify.lock())
            {
                verifyButton->Enabled(false);
            }

            if (const auto sendButton = weakSend.lock())
            {
                sendButton->Enabled(false);
            }

            status->Set(Tr("common.signingIn"));
            mSession.View().refresh();
            mSession.Tones().VerifyCode(
                address, entered,
                [this, alive, closed, verifying, codeSent, status, weakSend, weakVerify](const tones::Response& r) {
                    *verifying = false;

                    if (!alive.lock() || *closed)
                    {
                        return;
                    }

                    if (!r.ok)
                    {
                        if (const auto verifyButton = weakVerify.lock())
                        {
                            verifyButton->Enabled(*codeSent);
                        }

                        if (const auto sendButton = weakSend.lock())
                        {
                            sendButton->Enabled(true);
                        }

                        status->Set(Tr("toneSharing.signInFailed", {{"message", r.error}}));
                        mSession.View().refresh();
                        return;
                    }

                    *closed = true;
                    DismissOverlay();
                    LoadTones(false); // My Content's lists, now there is someone to list them for
                    Mark(kPage);
                });
        };
        verify->OnClick(signIn);
        code->on_enter = [signIn](std::string_view) {
            signIn();
            return true;
        };
        actions = {send, verify};
    }
    else
    {
        auto [nameElement, name] = field(Tr("app.howYourNameAppearsOn"), account ? account->displayName : "");
        auto bio = el::share(el::basic_text_box(account ? account->bio : std::string(), Font(Weight::Regular)));
        auto bioField = VScroll(el::share(el::margin(el::rect{10.0f, 8.0f, 10.0f, 8.0f}, el::hold(bio))));
        auto note = std::make_shared<Text>(mTheme, Tr("library.yourAvatarIsSetIn"), 11.0f);
        note->Colour(mTheme.TextMuted());
        auto profileStatus = std::make_shared<Text>(mTheme, "", 11.5f);
        profileStatus->Colour(mTheme.TextSecondary());
        rows.insert(rows.end(), {label(Tr("common.creatorName")), FixedHeight(36, nameElement), VGap(8),
                                 label(Tr("common.bio")), FixedHeight(76, Rounded(mTheme.Tertiary(), 3.0f, bioField)),
                                 VGap(6), FixedHeight(20, note), FixedHeight(22, profileStatus)});
        auto save = DialogButton(Tr("common.saveProfile"), {}, true);
        save->OnClick([this, read, name = Weak(name), bio = std::weak_ptr<el::basic_text_box>(bio), profileStatus,
                       weakSave = std::weak_ptr<Button>(save)] {
            const auto trimmed = [](std::string text) {
                const auto first = text.find_first_not_of(" \t\r\n");
                return first == std::string::npos ? std::string()
                                                  : text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
            };
            const auto bioBox = bio.lock();
            nlohmann::json body{{"displayName", TruncateUtf8(trimmed(read(name)), 80)},
                                {"bio", TruncateUtf8(trimmed(bioBox ? bioBox->get_utf8() : std::string()), 600)}};
            profileStatus->Set(Tr("common.savingProfile"));

            if (const auto button = weakSave.lock())
            {
                button->Enabled(false);
            }

            mSession.View().refresh();
            mSession.Tones().Patch(
                tones::kProfilePath, body, [this, profileStatus, weakSave](const tones::Response& r) {
                    profileStatus->Set(r.ok ? Tr("common.profileSaved")
                                            : Tr("toneSharing.profileSaveFailed", {{"message", r.error}}));

                    if (const auto button = weakSave.lock())
                    {
                        button->Enabled(true);
                    }

                    if (r.ok)
                    {
                        mSession.Tones().RefreshAccount();
                        LoadTones(false);
                        Mark(kPage);
                    }

                    mSession.View().refresh();
                });
        });
        auto signOut = DialogButton(
            Tr("common.signOut"),
            [this] {
                OpenConfirm(Tr("library.signOutOfToneSharing"), Tr("library.thisSignsSoundshedGuitarOut"),
                            Tr("common.signOut2"), [this] {
                                mSession.Tones().SignOut();
                                LoadTones(false); // My Content empties
                                Mark(kPage);
                            });
            },
            false);
        actions = {signOut, save};
    }

    ShowDialog({.title = Tr("common.account"),
                .body = Col(rows),
                .actions = actions,
                .width = 460.0f,
                .height = signedIn ? 420.0f : 330.0f});
    mOnOverlayClosed = [closed] { *closed = true; };
}

void Shell::TickToneSearch()
{
    if (!mTonesSearchPending || std::chrono::steady_clock::now() < mTonesSearchDue)
    {
        return;
    }

    mTonesSearchPending = false;

    if (mTonesTyped == mTonesQuery)
    {
        return;
    }

    mTonesQuery = mTonesTyped;
    LoadTones(false);
    Mark(kPage);
}

void Shell::DeleteMyTone(const tones::Tone& tone)
{
    const bool pack = tone.IsPack();
    OpenConfirm(
        pack ? Tr("library.deletePack") : Tr("common.deletePreset"),
        Tr("toneSharing.deleteThisCannotBeUndone",
           {{"kind", (pack ? Tr("toneSharing.packLower") : Tr("toneSharing.presetLower"))}, {"title", tone.title}}),
        Tr("common.delete"), [this, pack, id = tone.id] {
            mSession.Tones().Delete(
                pack ? tones::PackPath(id) : tones::ItemPath(id), [this, pack](const tones::Response& r) {
                    if (!r.ok)
                    {
                        ShowToast(Tr("library.deleteFailed"), r.error, true);
                        return;
                    }

                    ShowToast(pack ? Tr("library.packDeleted") : Tr("library.presetDeleted"), {}, false);
                    LoadTones(false);
                    Mark(kPage);
                });
        });
}

void Shell::ShareTone(const tones::Tone& tone)
{
    el::set_clipboard({{"text/plain", tones::ShareLink(tone)}});
    ShowToast(Tr("library.linkCopied"), tone.title, false);
}

// ── The three sections (tonesPanel/tabs.ts) ──────────────────────────────────────

namespace
{
/// One of the strip's tabs (.tones-tab-btn, .tab-btn): muted text, a button face under the
/// pointer, and the open one on the face with an accent edge.
class TonesSectionButton final : public Pressable
{
  public:
    TonesSectionButton(const Theme& theme, std::string label, bool active)
        : mTheme(theme), mLabel(std::move(label)), mActive(active)
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::Tab;
        info.name = NameOr(mLabel);
        info.selected = mActive;
        return info;
    }

    [[nodiscard]] float Width() const
    {
        return MeasureTextWidth(mLabel, LabelFont()) + 24.0f;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float w = Width(), h = metrics::Hit(28.0f, 40.0f);
        return {{w, h}, {w, h}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = metrics::Face(ctx.bounds, ctx.bounds.width(), 28.0f);

        if (mActive || mHover)
        {
            cnv.fill_style(mTheme.ButtonBg());
            cnv.fill_round_rect(b, 8.0f);
        }

        if (mActive)
        {
            // The border and the inset ring: two pixels of the accent.
            cnv.stroke_style(mTheme.Accent());
            cnv.line_width(2.0f);
            cnv.stroke_round_rect(b.inset(1.0f, 1.0f), 7.0f);
        }

        FillText(cnv, mLabel, LabelFont(), mActive || mHover ? mTheme.Ink() : mTheme.TextMuted(), b, HAlign::Centre);
    }

  private:
    static el::font_descr LabelFont()
    {
        return Font(Weight::Medium).size(12.0f);
    }

    const Theme& mTheme;
    std::string mLabel;
    bool mActive;
};
} // namespace

bool Shell::TonesSectionOn(TonesSection section) const
{
    using guitarfx::uiclient::Feature;

    switch (section)
    {
    case TonesSection::Community:
        return guitarfx::uiclient::IsFeatureEnabled(mState, Feature::OnlineTones);
    case TonesSection::Tone3000:
        return guitarfx::uiclient::IsFeatureEnabled(mState, Feature::OnlineTones);
    default:
        return true;
    }
}

Shell::TonesSection Shell::ResolveTonesSection(TonesSection wanted) const
{
    if (TonesSectionOn(wanted))
    {
        return wanted;
    }

    // Your Presets has no feature switch, so there is always one.
    for (const auto section :
         {TonesSection::Community, TonesSection::Local, TonesSection::Tone3000, TonesSection::ModelsIrs})
    {
        if (TonesSectionOn(section))
        {
            return section;
        }
    }

    return TonesSection::Local;
}

void Shell::OpenTonesCommunity(TonesTab tab)
{
    mTonesSection = TonesSection::Community;
    mTonesTab = tab;
    mTonesPage = 1;
    LoadTones(false);
    ShowPage(Page::Tones);
    Mark(kPage);
}

Ptr Shell::BuildTonesPage()
{
    // A section starts only once it is on screen: Community's feed, or Tone 3000's first search.
    const auto section = ResolveTonesSection(mTonesSection);
    mTonesSection = section;

    // The strip (.tones-tabs): the sections that are on, in their order, Left and Right moving
    // between them (they are one Tab stop, as a tab list).
    std::vector<Ptr> tabs;

    for (const auto& [label, which] : {std::pair{Tr("common.communityPresets"), TonesSection::Community},
                                       std::pair{Tr("common.yourPresets"), TonesSection::Local},
                                       std::pair{Tr("common.tone3000"), TonesSection::Tone3000},
                                       std::pair{Tr("library.modelsIrs"), TonesSection::ModelsIrs}})
    {
        if (!TonesSectionOn(which))
        {
            continue;
        }

        auto tab = std::make_shared<TonesSectionButton>(mTheme, label, which == section);
        tab->onClick = [this, which] {
            if (mTonesSection == which)
            {
                return;
            }

            mTonesSection = which;
            Mark(kPage);
        };

        if (!tabs.empty())
        {
            tabs.push_back(HGap(4));
        }

        tabs.push_back(tab);
    }

    Ptr content;

    switch (section)
    {
    case TonesSection::Local:
        content = BuildTonesLocal();
        break;
    case TonesSection::Tone3000:
        content = BuildTonesTone3000();
        break;
    case TonesSection::ModelsIrs:
        content = ModelsIrs().Build();
        break;
    default:
        content = BuildTonesCommunity();
        break;
    }

    // The page's padding (.panel-content, 24 px; 10 at the compact size), the strip, its rule, and
    // the section under it.
    const float padX = mWide ? 24.0f : 10.0f;
    const float stripHeight = metrics::Hit(28.0f, 40.0f);
    tabs.push_back(Stretch());
    auto strip = Pad(padX, mWide ? 14.0f : 8.0f, padX, mWide ? 8.0f : 6.0f, FixedHeight(stripHeight, Row(tabs)));
    auto rule =
        Pad(padX, 0, padX, 0, FixedHeight(1, Fill(mTheme.Text().opacity(0.06f), std::make_shared<el::element>())));

    return Over(Col({strip, rule, content}), std::make_shared<StageBackdrop>(mTheme));
}

ModelsIrsPage& Shell::ModelsIrs()
{
    if (!mModelsIrs)
    {
        mModelsIrs = std::make_shared<ModelsIrsPage>(*this);
    }

    return *mModelsIrs;
}

void Shell::OpenCollection(LibraryCollection collection)
{
    mTonesSection = TonesSection::ModelsIrs;
    ModelsIrs().OpenCollection(collection);
    ShowPage(Page::Tones);
    Mark(kPage);
}

void Shell::OpenModelsIrs(bool folders)
{
    mTonesSection = TonesSection::ModelsIrs;
    ModelsIrs().Open(folders);
    ShowPage(Page::Tones);
    Mark(kPage);
}
} // namespace nanoq::ui
