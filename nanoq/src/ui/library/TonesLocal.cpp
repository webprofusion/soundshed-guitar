// Tones > Your Presets, as the web UI's (tonesPanel/localPresets.ts, css/tones.css): the presets on
// this machine, with the folders down the side and the setlist builder down the right. The search,
// filters, folders and rows are the chooser's (presets/PresetBrowser.cpp), and what they are set to.
//
// A press loads a preset and the page stays where it is: loading is heard, not a trip to the chain.
// A row can be dragged too, onto the setlist builder (TonesSetlist.cpp) or a folder.

#include "config/AppConfig.generated.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/PresetBrowse.h"

#include <algorithm>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

std::string Shell::TonesLocalSignature() const
{
    // The search typed here refills the list alone (RebuildPresetList); the chooser's is news.
    std::string s = PresetFolderShown() + "|" + PresetSourceFilterValue(ActivePresetSourceFilter(mState)) + "|" +
                    PresetSortValue(ActivePresetSort(mState)) + "|" +
                    (mLocal.searchBox && mLocal.searchBox->get_utf8() == mPresetSearch ? "" : mPresetSearch) + "|" +
                    mState.activePresetId + "|" + mLoadingPresetId + "|" + (mWide ? "W" : "") +
                    std::to_string(static_cast<int>(ViewSize().x / 32.0f)) + "|" +
                    std::to_string(mState.presetList.size());

    for (const auto& tag : mPresetTags)
    {
        s += "|t" + tag;
    }

    for (const auto& p : mState.presetList)
    {
        s += "|" + p.id + ":" + p.name + ":" + p.description;

        for (const auto& tag : p.tags)
        {
            s += "," + tag;
        }
    }

    for (const auto& id : mState.presetFavorites)
    {
        s += "|f" + id;
    }

    s += "|" + TonesSetlistSignature();

    for (const auto& id : mState.presetRecents)
    {
        s += "|r" + id;
    }

    for (const auto& [folder, depth] : FlattenPresetFolders(mState.presetFolders))
    {
        s += "|d" + folder->id + ":" + folder->name + ":" + std::to_string(folder->presetIds.size());
    }

    return s;
}

Ptr Shell::BuildTonesLocal()
{
    // The search keeps its focus while the page is rebuilt round it.
    auto search = BuildPresetSearch(mLocal);

    if (mLocal.searchBox->is_focus())
    {
        mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), box = std::weak_ptr(mLocal.searchBox)] {
            const auto field = box.lock();

            if (alive.lock() && field && field == mLocal.searchBox)
            {
                FocusInView(mSession.View(), *field);
            }
        });
    }

    // Another folder or filter starts at the top.
    std::string key = PresetFolderShown() + "|" + PresetSourceFilterValue(ActivePresetSourceFilter(mState)) + "|" +
                      PresetSortValue(ActivePresetSort(mState));

    for (const auto& tag : mPresetTags)
    {
        key += "|" + tag;
    }

    if (key != mLocalScrollKey)
    {
        mLocal.listScroll.reset();
        mLocalScrollKey = std::move(key);
    }

    if (Phone())
    {
        return BuildTonesLocalPhone(std::move(search));
    }

    // The folders stay at the left down to 480 px wide; narrower, they go above the list.
    const bool foldersBeside = mWide || StageWidth() >= 480.0f;
    const float foldersWidth = !foldersBeside ? 0.0f : mWide ? 230.0f : StageWidth() >= 760.0f ? 190.0f : 170.0f;
    const float padLeft = mWide ? 14.0f : metrics::kPagePad;
    const float available = StageWidth() - foldersWidth - padLeft - 14.0f;

    // The setlist builder goes at the right while the list keeps room beside it, else under it.
    constexpr float kMinListWidth = 230.0f;
    constexpr float kMinSetlistWidth = 240.0f;
    constexpr float kRuleWidth = 13.0f;
    const bool setlistShown = TonesSetlistShown();
    const float setlistRoom = available - kMinListWidth - 14.0f - kRuleWidth;
    const bool setlistBeside = setlistShown && setlistRoom >= kMinSetlistWidth;
    const float setlistWidth =
        setlistBeside ? std::min(StageWidth() - foldersWidth >= 900.0f ? 300.0f : 260.0f, setlistRoom) : 0.0f;
    const float listWidth = std::max(140.0f, available - (setlistBeside ? setlistWidth + kRuleWidth : 0.0f));

    // The toolbar: the search, All / User / Factory and the setlist builder's button, over the tag filter.
    auto setlistToggle = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    setlistToggle->Size(74, 30).Label(Tr("common.setlist"), 11.0f).Lit(setlistShown);
    setlistToggle->AccessName(Tr("common.setlistBuilder"));
    setlistToggle->onClick = [this, setlistShown] {
        mSession.Commands().SetSetting(guitarfx::settings::kTonesLocalSetlistPanel, !setlistShown);
        Mark(kPage);
    };
    std::vector<Ptr> column;
    constexpr float kToolsWidth = kPresetSourcesWidth + 8.0f + 74.0f;

    if (listWidth >= 140.0f + 8.0f + kToolsWidth)
    {
        column.push_back(FixedHeight(30, Row({WidthRange(140.0f, el::full_extent, search), HGap(8),
                                              BuildPresetSources(), HGap(8), setlistToggle})));
    }
    else
    {
        column.push_back(FixedHeight(30, search));
        column.push_back(VGap(6));
        column.push_back(FixedHeight(30, Row({BuildPresetSources(), Stretch(), setlistToggle})));
    }

    column.push_back(VGap(6));

    column.push_back(BuildPresetFilterRow(mLocal));

    mLocal.list = MakeSlot();
    Fill(*mLocal.list, BuildPresetListContent(mLocal));
    column.push_back(VGap(4));
    column.push_back(mLocal.list);

    if (setlistShown && !setlistBeside)
    {
        column.push_back(VGap(10));
        column.push_back(FixedHeight(320, BuildTonesSetlist(listWidth)));
    }

    const float top = mWide ? 12.0f : metrics::kPagePadTop;
    const auto rule = [this] { return el::share(Surface(mTheme.Border(), mTheme.Border(), 0.0f)); };
    Ptr main = Pad(padLeft, top, 14, 0, Col(std::move(column)));

    if (setlistBeside)
    {
        // Down the right, a rule between it and the list (.tones-setlist-builder's border).
        main = Row({main, Pad(0, top, 0, 16, FixedWidth(1, rule())), HGap(12),
                    FixedWidth(setlistWidth, Pad(0, top, 14, 0, BuildTonesSetlist(setlistWidth - 14.0f)))});
    }

    auto folders = BuildFolderColumn(mLocal);

    if (!foldersBeside)
    {
        return Col({FixedHeight(150, Pad(10, 6, 2, 6, folders)), FixedHeight(1, rule()), main});
    }

    return Row(
        {FixedWidth(foldersWidth - 1.0f, Pad(mWide ? 14.0f : 8.0f, top, 2, 0, folders)), FixedWidth(1, rule()), main});
}
} // namespace nanoq::ui
