// Full Preset Details modal for both local presets and Tone Sharing community presets.
//
// Mirrors core/ui/ts/presets/detailsModal.ts, localDetails.ts, and toneSharingPanel/itemDetail.ts:
// header with Share button (for community presets), badges, full description, tags, creator,
// metadata grid, scene tabs, read-only signal chain (reusing BuildReadOnlyChain), resource summary,
// compact demo audio controls that audition through the viewed preset & scene, and Preview /
// Previewing · Stop (cancelling preview + demo audio) / Download / Load / Favourite footer actions.

#include "ui/dialogs/DialogChrome.h"
#include "ui/input/AccessBridge.h"
#include "ui/library/ToneCard.h"
#include "ui/presets/PresetRow.h"
#include "ui/shell/FrameParts.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/ToneSharing.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <map>
#include <set>
#include <sstream>
#include <string>
#include <vector>

namespace nanoq::ui
{
namespace tones = guitarfx::uiclient::tones;
using namespace frame;

struct Shell::PresetDetailViewState
{
    bool isCommunity = false;
    std::string id;
    tones::Tone communityTone;
    std::optional<guitarfx::Preset> preset;
    bool loadingPreset = false;
    std::string loadError;
    int selectedSceneIndex = 0;

    std::map<std::string, std::string> resourceNames;
    std::map<std::string, std::string> blendNames;
    std::set<std::string> bundledResourceIds;
    std::map<std::string, std::string> remoteResourceNames;
    std::weak_ptr<el::port_base> bodyScroll;
    std::string shownTitle, shownDescription; // what a screen reader is told of the dialog
};

namespace
{
/// Multi-line wrapped text that calculates its exact height for a given width.
class MultiLineText final : public el::element
{
  public:
    MultiLineText(std::string text, float size, int maxLines, el::color colour, float approxWidth)
        : mText(std::move(text)), mSize(size), mMaxLines(maxLines), mColour(colour), mApproxWidth(approxWidth)
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const auto font = Font(Weight::Regular).size(mSize);
        const float w = MeasureTextWidth(mText, font);
        const int estLines =
            std::clamp(static_cast<int>(std::ceil(w / std::max(80.0f, mApproxWidth))) + CountNewlines(), 1, mMaxLines);
        const float h = static_cast<float>(estLines) * (mSize + 5.0f);
        return {{40.0f, h}, {el::full_extent, h}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto font = Font(Weight::Regular).size(mSize);
        const float width = ctx.bounds.width();
        float y = ctx.bounds.top;
        const auto lines = WrapLines(cnv, mText, font, width, mMaxLines);

        for (const auto& line : lines)
        {
            FillText(cnv, line, font, mColour, el::rect{ctx.bounds.left, y, ctx.bounds.right, y + mSize + 5.0f},
                     HAlign::Left);
            y += mSize + 5.0f;
        }
    }

  private:
    [[nodiscard]] int CountNewlines() const
    {
        return static_cast<int>(std::count(mText.begin(), mText.end(), '\n'));
    }

    std::string mText;
    float mSize;
    int mMaxLines;
    el::color mColour;
    float mApproxWidth;
};

/// A rounded pill chip (badge or tag).
class PillChip final : public el::element
{
  public:
    PillChip(std::string text, el::color ink, el::color fill, el::color border, float fontSize = 10.5f,
             Weight weight = Weight::SemiBold)
        : mText(std::move(text)), mInk(ink), mFill(fill), mBorder(border), mFontSize(fontSize), mWeight(weight)
    {
        mWidth = std::ceil(MeasureTextWidth(mText, Font(mWeight).size(mFontSize))) + 18.0f;
    }

    [[nodiscard]] float Width() const noexcept
    {
        return mWidth;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mWidth, 22.0f}, {mWidth, 22.0f}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(0.5f, 0.5f);
        cnv.fill_style(mFill);
        cnv.fill_round_rect(b, 11.0f);
        cnv.stroke_style(mBorder);
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b, 11.0f);
        FillText(cnv, mText, Font(mWeight).size(mFontSize), mInk, b, HAlign::Centre);
    }

  private:
    std::string mText;
    el::color mInk, mFill, mBorder;
    float mFontSize;
    Weight mWeight;
    float mWidth = 40.0f;
};

/// WebView-style dialog frame (.preset-details-content): 3 px top accent bar, tinted header
/// wash, body, and footer rule.
class DetailsDialogFace final : public el::element
{
  public:
    DetailsDialogFace(const Theme& theme, float headerH, float footerH)
        : mTheme(theme), mHeaderH(headerH), mFooterH(footerH)
    {
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        cnv.fill_style(mTheme.ModalBg());
        cnv.fill_round_rect(b, kDialogRadius);
        const auto& backdrops = mTheme.Controls().backdrops;
        DrawBackdrop(cnv, mTheme, b, backdrops.modal, false, kDialogRadius);
        {
            auto state = cnv.new_state();
            cnv.add_round_rect(b, kDialogRadius);
            cnv.clip();

            if (mHeaderH > 0.0f)
            {
                const el::rect band{b.left, b.top, b.right, b.top + mHeaderH};
                cnv.fill_style(mTheme.ModalRaised());
                cnv.fill_rect(band);
                DrawBackdrop(cnv, mTheme, band, backdrops.modalHeader, false);
                artist::canvas::linear_gradient wash{band.top_left(), band.bottom_left()};
                wash.add_color_stop(0.0f, mTheme.Accent().opacity(0.12f));
                wash.add_color_stop(1.0f, mTheme.Accent().opacity(0.0f));
                cnv.fill_style(wash);
                cnv.fill_rect(band);

                // 3 px top accent border matching .preset-details-content
                cnv.fill_style(mTheme.Accent());
                cnv.fill_rect(el::rect{b.left, b.top, b.right, b.top + 3.0f});
            }

            if (mFooterH > 0.0f)
            {
                cnv.fill_style(mTheme.ModalRaised());
                cnv.fill_rect(el::rect{b.left, b.bottom - mFooterH, b.right, b.bottom});
            }
        }
        cnv.fill_style(mTheme.ModalRule());

        if (mHeaderH > 0.0f)
        {
            cnv.fill_rect(el::rect{b.left, b.top + mHeaderH - 1.0f, b.right, b.top + mHeaderH});
        }

        if (mFooterH > 0.0f)
        {
            cnv.fill_rect(el::rect{b.left, b.bottom - mFooterH, b.right, b.bottom - mFooterH + 1.0f});
        }

        cnv.stroke_style(mTheme.ModalBorder());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), kDialogRadius);
    }

  private:
    const Theme& mTheme;
    float mHeaderH, mFooterH;
};

/// One stat cell in the overview metadata grid (.preset-details-meta-item): uppercase muted
/// label over a bold value inside a raised rounded box.
class MetaCard final : public el::element
{
  public:
    MetaCard(const Theme& theme, std::string label, std::string value)
        : mTheme(theme), mLabel(Upper(std::move(label))), mValue(std::move(value))
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{80.0f, 46.0f}, {el::full_extent, 46.0f}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(0.5f, 0.5f);
        cnv.fill_style(mTheme.ModalRaised());
        cnv.fill_round_rect(b, 6.0f);
        cnv.stroke_style(mTheme.ModalRule());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b, 6.0f);

        const float x = b.left + 10.0f;
        const float w = std::max(20.0f, b.width() - 20.0f);
        const auto labelFont = Font(Weight::SemiBold).size(11.0f);
        const auto valueFont = Font(Weight::SemiBold).size(12.5f);
        FillText(cnv, Ellipsize(cnv, mLabel, labelFont, w), labelFont, mTheme.ModalTextMuted(),
                 el::rect{x, b.top + 6.0f, x + w, b.top + 20.0f}, HAlign::Left);
        FillText(cnv, Ellipsize(cnv, mValue, valueFont, w), valueFont, mTheme.ModalText(),
                 el::rect{x, b.top + 22.0f, x + w, b.bottom - 5.0f}, HAlign::Left);
    }

  private:
    const Theme& mTheme;
    std::string mLabel, mValue;
};

/// Lays out metadata stat cards into a responsive grid (.preset-details-meta-grid).
Ptr BuildMetaGrid(const Theme& theme, const std::vector<std::pair<std::string, std::string>>& items, float maxWidth)
{
    const int cols = std::clamp(static_cast<int>((maxWidth + 8.0f) / 158.0f), 2, 5);
    std::vector<Ptr> rows;

    for (std::size_t i = 0; i < items.size(); i += static_cast<std::size_t>(cols))
    {
        if (!rows.empty())
        {
            rows.push_back(VGap(8.0f));
        }

        std::vector<Ptr> row;

        for (int c = 0; c < cols; ++c)
        {
            if (c > 0)
            {
                row.push_back(HGap(8.0f));
            }

            const std::size_t idx = i + static_cast<std::size_t>(c);

            if (idx < items.size())
            {
                row.push_back(std::make_shared<MetaCard>(theme, items[idx].first, items[idx].second));
            }
            else
            {
                row.push_back(std::make_shared<el::element>());
            }
        }

        rows.push_back(FixedHeight(46.0f, Row(row)));
    }

    return Col(rows);
}

/// Creator info card (.preset-details-creator): circular 34 px avatar (or initial fallback),
/// display name, secondary @handle, and optional wrapped bio.
class CreatorCard final : public el::element
{
  public:
    CreatorCard(const Theme& theme, std::string primary, std::string secondary, std::string bio,
                std::shared_ptr<artist::image> avatar, float availWidth)
        : mTheme(theme), mPrimary(std::move(primary)), mSecondary(std::move(secondary)), mBio(std::move(bio)),
          mAvatar(std::move(avatar))
    {
        float h = 20.0f + 16.0f;

        if (!mSecondary.empty())
        {
            h += 14.0f;
        }

        if (!mBio.empty())
        {
            const float textW = std::max(120.0f, availWidth - 68.0f);
            const float bioW = MeasureTextWidth(mBio, Font(Weight::Regular).size(11.5f));
            const int lines = std::clamp(static_cast<int>(std::ceil(bioW / textW)), 1, 4);
            h += 4.0f + static_cast<float>(lines) * 16.0f;
        }

        mHeight = std::max(54.0f, h);
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{120.0f, mHeight}, {el::full_extent, mHeight}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(0.5f, 0.5f);
        cnv.fill_style(mTheme.ModalRaised());
        cnv.fill_round_rect(b, 8.0f);
        cnv.stroke_style(mTheme.ModalRule());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b, 8.0f);

        const float avX = b.left + 12.0f;
        const float avY = b.top + (b.height() - 34.0f) * 0.5f;
        const el::rect avRect{avX, avY, avX + 34.0f, avY + 34.0f};
        const el::point avCentre{avX + 17.0f, avY + 17.0f};

        if (mAvatar)
        {
            auto state = cnv.new_state();
            cnv.add_circle(artist::circle(avCentre, 17.0f));
            cnv.clip();
            DrawImageCovering(cnv, *mAvatar, avRect);
        }
        else
        {
            cnv.fill_style(mTheme.Accent().opacity(0.16f));
            cnv.add_circle(artist::circle(avCentre, 17.0f));
            cnv.fill();
            const std::size_t off = (!mPrimary.empty() && mPrimary[0] == '@' && mPrimary.size() > 1) ? 1 : 0;
            const std::string initial =
                mPrimary.empty() ? "?" : Upper(TruncateUtf8(std::string_view(mPrimary).substr(off), 1));
            FillText(cnv, initial, Font(Weight::SemiBold).size(13.0f), mTheme.ModalText(), avRect, HAlign::Centre);
        }

        cnv.stroke_style(mTheme.ModalRule());
        cnv.line_width(1.0f);
        cnv.add_circle(artist::circle(avCentre, 17.0f));
        cnv.stroke();

        const float tx = avRect.right + 10.0f;
        const float tw = std::max(40.0f, b.right - 12.0f - tx);
        float y = b.top + 10.0f;
        const auto nameFont = Font(Weight::SemiBold).size(12.5f);
        FillText(cnv, Ellipsize(cnv, mPrimary, nameFont, tw), nameFont, mTheme.ModalText(),
                 el::rect{tx, y, tx + tw, y + 16.0f}, HAlign::Left);
        y += 16.0f;

        if (!mSecondary.empty())
        {
            const auto handleFont = Font(Weight::Regular).size(11.0f);
            FillText(cnv, Ellipsize(cnv, mSecondary, handleFont, tw), handleFont, mTheme.ModalTextMuted(),
                     el::rect{tx, y, tx + tw, y + 14.0f}, HAlign::Left);
            y += 14.0f;
        }

        if (!mBio.empty())
        {
            y += 4.0f;
            const auto bioFont = Font(Weight::Regular).size(11.5f);

            for (const auto& line : WrapLines(cnv, mBio, bioFont, tw, 4))
            {
                FillText(cnv, line, bioFont, mTheme.ModalTextSecondary(), el::rect{tx, y, tx + tw, y + 16.0f},
                         HAlign::Left);
                y += 16.0f;
            }
        }
    }

  private:
    const Theme& mTheme;
    std::string mPrimary, mSecondary, mBio;
    std::shared_ptr<artist::image> mAvatar;
    float mHeight = 54.0f;
};

/// Structured resource summary chip (.preset-details-resource-chip): [KIND] Name [Status].
class ResourceChip final : public el::element
{
  public:
    ResourceChip(const Theme& theme, std::string kind, std::string name, std::string status, bool missing,
                 float maxWidth)
        : mTheme(theme), mKind(Upper(std::move(kind))), mName(std::move(name)), mStatus(std::move(status)),
          mMissing(missing)
    {
        mKindW = std::ceil(MeasureTextWidth(mKind, Font(Weight::SemiBold).size(11.0f)));
        mStatusW =
            mStatus.empty() ? 0.0f : (std::ceil(MeasureTextWidth(mStatus, Font(Weight::SemiBold).size(11.0f))) + 12.0f);
        const float nameW = std::ceil(MeasureTextWidth(mName, Font(Weight::Medium).size(11.5f)));
        const float raw = 20.0f + mKindW + 6.0f + nameW + (mStatusW > 0.0f ? (6.0f + mStatusW) : 0.0f);
        mWidth = std::min(maxWidth, std::max(64.0f, raw));
    }

    [[nodiscard]] float Width() const noexcept
    {
        return mWidth;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mWidth, 26.0f}, {mWidth, 26.0f}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(0.5f, 0.5f);
        cnv.fill_style(mTheme.ModalRaised());
        cnv.fill_round_rect(b, 6.0f);
        cnv.stroke_style(mMissing ? mTheme.Warning().opacity(0.65f) : mTheme.ModalRule());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b, 6.0f);

        float x = b.left + 10.0f;
        const auto kindFont = Font(Weight::SemiBold).size(11.0f);
        FillText(cnv, mKind, kindFont, mTheme.ModalTextMuted(), el::rect{x, b.top, x + mKindW + 2.0f, b.bottom},
                 HAlign::Left);
        x += mKindW + 6.0f;

        const float statusRight = b.right - 10.0f;
        const float nameRight = mStatusW > 0.0f ? (statusRight - mStatusW - 6.0f) : statusRight;
        const auto nameFont = Font(Weight::Medium).size(11.5f);
        FillText(cnv, Ellipsize(cnv, mName, nameFont, std::max(20.0f, nameRight - x)), nameFont, mTheme.ModalText(),
                 el::rect{x, b.top, std::max(x + 20.0f, nameRight), b.bottom}, HAlign::Left);

        if (mStatusW > 0.0f)
        {
            const el::rect pill{statusRight - mStatusW, b.top + 4.0f, statusRight, b.bottom - 4.0f};
            cnv.fill_style(mMissing ? mTheme.Warning().opacity(0.22f) : mTheme.Accent().opacity(0.16f));
            cnv.fill_round_rect(pill, 9.0f);
            FillText(cnv, mStatus, Font(Weight::SemiBold).size(11.0f),
                     mMissing ? mTheme.ModalText() : mTheme.ModalTextSecondary(), pill, HAlign::Centre);
        }
    }

  private:
    const Theme& mTheme;
    std::string mKind, mName, mStatus;
    bool mMissing = false;
    float mKindW = 0.0f, mStatusW = 0.0f, mWidth = 80.0f;
};

Ptr WrapResourceChips(const std::vector<std::shared_ptr<ResourceChip>>& chips, float maxWidth)
{
    std::vector<Ptr> rows, row;
    float used = 0.0f;
    constexpr float kGap = 8.0f;

    for (const auto& chip : chips)
    {
        const float w = chip->Width();

        if (!row.empty() && used + kGap + w > maxWidth)
        {
            row.push_back(Stretch());
            rows.push_back(FixedHeight(26.0f, Row(row)));
            rows.push_back(VGap(8.0f));
            row.clear();
            used = 0.0f;
        }

        if (!row.empty())
        {
            row.push_back(HGap(kGap));
            used += kGap;
        }

        row.push_back(chip);
        used += w;
    }

    if (!row.empty())
    {
        row.push_back(Stretch());
        rows.push_back(FixedHeight(26.0f, Row(row)));
    }

    return Col(rows);
}

/// Lays out fixed-width chips into wrapped horizontal rows.
Ptr WrapChips(const std::vector<std::shared_ptr<PillChip>>& chips, float maxWidth)
{
    std::vector<Ptr> rows, row;
    float used = 0.0f;
    constexpr float kGap = 6.0f;

    for (const auto& chip : chips)
    {
        const float w = chip->Width();

        if (!row.empty() && used + kGap + w > maxWidth)
        {
            row.push_back(Stretch());
            rows.push_back(FixedHeight(22.0f, Row(row)));
            rows.push_back(VGap(6.0f));
            row.clear();
            used = 0.0f;
        }

        if (!row.empty())
        {
            row.push_back(HGap(kGap));
            used += kGap;
        }

        row.push_back(chip);
        used += w;
    }

    if (!row.empty())
    {
        row.push_back(Stretch());
        rows.push_back(FixedHeight(22.0f, Row(row)));
    }

    return Col(rows);
}

std::string FormatCompactCount(std::int64_t value)
{
    if (value >= 1000000)
    {
        char buf[32];
        std::snprintf(buf, sizeof(buf), "%.1fM", static_cast<double>(value) / 1000000.0);
        return buf;
    }

    if (value >= 1000)
    {
        char buf[32];
        std::snprintf(buf, sizeof(buf), "%.1fk", static_cast<double>(value) / 1000.0);
        return buf;
    }

    return std::to_string(value);
}

const guitarfx::uiclient::LibraryResource* FindLibraryResource(const guitarfx::uiclient::ClientState& state,
                                                               const std::string& type, const std::string& id)
{
    if (id.empty())
    {
        return nullptr;
    }

    const auto it = state.resources.find(type);

    if (it == state.resources.end())
    {
        return nullptr;
    }

    for (const auto& entry : it->second)
    {
        if (entry.id == id)
        {
            return &entry;
        }
    }

    return nullptr;
}

std::string FindPresetFolderPath(const std::vector<guitarfx::uiclient::PresetFolder>& folders,
                                 const std::string& presetId, const std::string& prefix = {})
{
    for (const auto& f : folders)
    {
        const std::string path = prefix.empty() ? f.name : (prefix + " / " + f.name);

        if (std::find(f.presetIds.begin(), f.presetIds.end(), presetId) != f.presetIds.end())
        {
            return path;
        }

        if (auto inner = FindPresetFolderPath(f.children, presetId, path); !inner.empty())
        {
            return inner;
        }
    }

    return {};
}

std::vector<guitarfx::PresetScene> ExtractScenes(const guitarfx::Preset& preset)
{
    if (!preset.scenes.empty())
    {
        std::vector<guitarfx::PresetScene> out;

        for (std::size_t i = 0; i < preset.scenes.size(); ++i)
        {
            auto s = preset.scenes[i];

            if (s.id.empty())
            {
                s.id = "scene-" + std::to_string(i + 1);
            }

            if (s.title.empty())
            {
                s.title = Tr("common.scene", {{"index", i + 1}});
            }

            out.push_back(std::move(s));
        }

        return out;
    }

    guitarfx::PresetScene fallback;
    fallback.id = "scene-1";
    fallback.title = Tr("presets.scene1");
    fallback.graph = preset.graph;
    return {std::move(fallback)};
}

std::string ResourceKindLabel(const std::string& type)
{
    const auto lower = Lower(type);

    if (lower == "nam")
    {
        return "NAM";
    }

    if (lower == "ir")
    {
        return Tr("common.ir");
    }

    if (lower == "wasm")
    {
        return Tr("presets.wasm");
    }

    if (lower == "plugin")
    {
        return Tr("common.plugin");
    }

    return type.empty() ? std::string(Tr("common.resource")) : Upper(type);
}

int CountGraphEffects(const guitarfx::SignalGraph& graph)
{
    int count = 0;

    for (const auto& n : graph.nodes)
    {
        if (!guitarfx::uiclient::IsBoundaryNode(n) && !guitarfx::uiclient::IsSplitterType(n.type) &&
            !guitarfx::uiclient::IsMixerType(n.type))
        {
            ++count;
        }
    }

    return count;
}
} // namespace

std::string Shell::PresetDetailSignature() const
{
    if (!mPresetDetail)
    {
        return {};
    }

    const auto& d = *mPresetDetail;
    const auto& service = mSession.Tones();
    const auto* clip = SelectedDemoClip();
    const bool repeat = mDemoRepeat;
    const bool fav = !d.isCommunity && std::find(mState.presetFavorites.begin(), mState.presetFavorites.end(), d.id) !=
                                           mState.presetFavorites.end();

    std::string s = (d.isCommunity ? "C:" : "L:") + d.id + "|sc" + std::to_string(d.selectedSceneIndex) +
                    (d.loadingPreset ? "|ld" : "|") + (d.preset.has_value() ? "p" : "") + "|" + d.loadError + "|" +
                    mState.activePresetId + "|" + mState.activeSceneId + "|" + TonePreviewSignature() + "|" +
                    (mState.demo.playing ? "dp1" : "dp0") + "|" + (clip ? clip->id : std::string{}) + "|" +
                    (repeat ? "rp1" : "rp0") + "|" + (fav ? "fv1" : "fv0") + "|" + mAppliedTheme + "|" +
                    std::to_string(static_cast<int>(ViewSize().x / 32.0f));
    return s;
}

void Shell::SyncPresetDetailModal()
{
    if (!mPresetDetail || !mOverlay || mOverlay != mPresetDetailOverlay)
    {
        return;
    }

    const auto sig = PresetDetailSignature();

    if (sig != mPresetDetailSignature)
    {
        ShowPresetDetailModal();
    }
}

void Shell::OpenLocalPresetDetail(const std::string& presetId)
{
    const auto summaryIt = std::find_if(mState.presetList.begin(), mState.presetList.end(),
                                        [&](const guitarfx::uiclient::PresetSummary& p) { return p.id == presetId; });

    if (summaryIt == mState.presetList.end() && (!mState.activePreset || mState.activePreset->id != presetId))
    {
        return;
    }

    const int gen = ++mPresetDetailGeneration;
    auto st = std::make_shared<PresetDetailViewState>();
    st->isCommunity = false;
    st->id = presetId;

    if (mState.activePreset && mState.activePreset->id == presetId)
    {
        st->preset = *mState.activePreset;
        const auto scenes = ExtractScenes(*st->preset);

        for (std::size_t i = 0; i < scenes.size(); ++i)
        {
            if (scenes[i].id == mState.activeSceneId)
            {
                st->selectedSceneIndex = static_cast<int>(i);
                break;
            }
        }
    }
    else
    {
        st->loadingPreset = true;
    }

    mPresetDetail = st;

    if (mOverlay && mOverlay != mPresetDetailOverlay)
    {
        mNextOverlayInterrupts = true;
    }

    ShowPresetDetailModal();

    if (st->loadingPreset)
    {
        mSession.Client().RequestPresetById(presetId, [this, gen, st](std::optional<guitarfx::Preset> loaded) {
            if (gen != mPresetDetailGeneration || mPresetDetail != st)
            {
                return;
            }

            st->loadingPreset = false;

            if (loaded)
            {
                st->preset = std::move(*loaded);
            }
            else
            {
                st->loadError = Tr("presets.couldNotLoadPresetSignal");
            }

            if (mOverlay && mOverlay == mPresetDetailOverlay)
            {
                ShowPresetDetailModal();
            }
        });
    }
}

void Shell::OpenCommunityPresetDetail(const tones::Tone& item)
{
    const int gen = ++mPresetDetailGeneration;
    auto st = std::make_shared<PresetDetailViewState>();
    st->isCommunity = true;
    st->id = item.id;
    st->communityTone = item;
    st->loadingPreset = true;

    mPresetDetail = st;

    if (mOverlay && mOverlay != mPresetDetailOverlay)
    {
        mNextOverlayInterrupts = true;
    }

    ShowPresetDetailModal();

    auto& service = mSession.Tones();
    // Fetch full item metadata (e.g. creator bio, latest stats) and archive in parallel.
    service.Get(tones::ItemPath(item.id), [this, gen, st](const tones::Response& response) {
        if (gen != mPresetDetailGeneration || mPresetDetail != st || !response.ok)
        {
            return;
        }

        if (auto fresh = tones::ParseItem(response.data))
        {
            st->communityTone = std::move(*fresh);

            if (mOverlay && mOverlay == mPresetDetailOverlay)
            {
                ShowPresetDetailModal();
            }
        }
    });

    service.FetchItemArchive(
        item.id, [this, gen, st](std::optional<guitarfx::uiclient::ToneService::ItemArchiveDetail> archive,
                                 const std::string& error) {
            if (gen != mPresetDetailGeneration || mPresetDetail != st)
            {
                return;
            }

            st->loadingPreset = false;

            if (archive)
            {
                st->preset = std::move(archive->preset);
                st->resourceNames = std::move(archive->resourceNames);
                st->blendNames = std::move(archive->blendNames);
                st->bundledResourceIds = std::move(archive->bundledResourceIds);
                st->remoteResourceNames = std::move(archive->remoteResourceNames);

                if (mSession.Tones().PreviewItemId() == st->id && !mState.activeSceneId.empty())
                {
                    const auto scenes = ExtractScenes(*st->preset);

                    for (std::size_t i = 0; i < scenes.size(); ++i)
                    {
                        if (scenes[i].id == mState.activeSceneId)
                        {
                            st->selectedSceneIndex = static_cast<int>(i);
                            break;
                        }
                    }
                }
            }
            else
            {
                st->loadError = error.empty() ? std::string(Tr("presets.couldNotLoadSignalChain2")) : error;
            }

            if (mOverlay && mOverlay == mPresetDetailOverlay)
            {
                ShowPresetDetailModal();
            }
        });
}

void Shell::ShowPresetDetailModal()
{
    if (!mPresetDetail)
    {
        return;
    }

    // Open already, it is filled again where it is.
    if (mOverlay && mOverlay == mPresetDetailOverlay)
    {
        mNextOverlayInterrupts = false;
        RedressOverlay();
    }
    else
    {
        ShowPageOverlay("presetDetails", [this] { return BuildPresetDetail(); });
        mPresetDetailOverlay = mOverlay;
    }

    NameOverlay(mPresetDetail->shownTitle, mPresetDetail->shownDescription);
}

Ptr Shell::BuildPresetDetail()
{
    auto st = mPresetDetail;
    auto& service = mSession.Tones();
    const auto view = ViewSize();
    const auto area = PageArea();
    const float dialogW = std::min(920.0f, std::max(360.0f, view.x - 48.0f));
    const float dialogH = std::min(720.0f, std::max(360.0f, view.y - 48.0f));
    // As a page, 14 px at the sides, and the scroll bar's 10.
    const float innerW = mWide ? dialogW - 40.0f : area.width() - 2.0f * kDialogPagePadX - 10.0f;

    const guitarfx::uiclient::PresetSummary* localSummary = nullptr;

    if (!st->isCommunity)
    {
        for (const auto& p : mState.presetList)
        {
            if (p.id == st->id)
            {
                localSummary = &p;
                break;
            }
        }
    }

    const std::string title =
        st->isCommunity
            ? (st->communityTone.title.empty() ? std::string(Tr("common.communityPreset")) : st->communityTone.title)
            : (st->preset && !st->preset->name.empty()
                   ? st->preset->name
                   : (localSummary && !localSummary->name.empty() ? localSummary->name
                                                                  : std::string(Tr("common.untitledPreset"))));
    const std::string description =
        st->isCommunity
            ? (!st->communityTone.description.empty() ? st->communityTone.description
                                                      : (st->preset ? st->preset->description : std::string{}))
            : (st->preset && !st->preset->description.empty()
                   ? st->preset->description
                   : (localSummary ? localSummary->description : std::string{}));
    const std::vector<std::string> tags =
        st->isCommunity ? st->communityTone.tags
                        : (st->preset && !st->preset->tags.empty()
                               ? st->preset->tags
                               : (localSummary ? localSummary->tags : std::vector<std::string>{}));

    st->shownTitle = title;
    st->shownDescription = description;

    const auto accent = mTheme.Accent();
    const auto entryId = st->isCommunity ? tones::ItemEntryId(st->id) : std::string{};
    const bool installed = st->isCommunity && tones::FindInstalled(mState.appSettings, entryId).has_value();
    const bool installing =
        st->isCommunity &&
        (service.IsDownloading(entryId) ||
         (mState.toneInstalls.count(entryId) > 0 &&
          mState.toneInstalls.at(entryId).status == guitarfx::uiclient::ToneInstall::Status::Installing));
    const bool previewing = st->isCommunity && service.PreviewItemId() == st->id;
    const bool previewLoading = previewing && service.IsPreviewLoading();
    const bool localActive = !st->isCommunity && mState.activePresetId == st->id;
    const bool localFav = !st->isCommunity && std::find(mState.presetFavorites.begin(), mState.presetFavorites.end(),
                                                        st->id) != mState.presetFavorites.end();

    std::vector<guitarfx::PresetScene> scenes;

    if (st->preset)
    {
        scenes = ExtractScenes(*st->preset);
        st->selectedSceneIndex =
            std::clamp(st->selectedSceneIndex, 0, std::max(0, static_cast<int>(scenes.size()) - 1));
    }

    const std::string selectedSceneId =
        (!scenes.empty() && st->selectedSceneIndex >= 0 && st->selectedSceneIndex < static_cast<int>(scenes.size()))
            ? scenes[static_cast<std::size_t>(st->selectedSceneIndex)].id
            : std::string{};

    // ── Header: WebView-style badges row above large 19 px title, Share + Close at right ──
    std::vector<std::shared_ptr<PillChip>> headerBadges;
    {
        const std::string kindLabel =
            st->isCommunity ? Tr("common.communityPreset")
                            : ((localSummary && localSummary->source == "factory") ? Tr("presets.factoryPreset")
                                                                                   : Tr("presets.localPreset"));
        headerBadges.push_back(std::make_shared<PillChip>(Upper(kindLabel), mTheme.ModalText(), accent.opacity(0.18f),
                                                          accent.opacity(0.45f), 11.0f, Weight::SemiBold));

        if (st->isCommunity && st->communityTone.featured)
        {
            headerBadges.push_back(std::make_shared<PillChip>(
                Upper(Tr("common.featured")), mTheme.ModalText(), mTheme.Warning().opacity(0.20f),
                mTheme.Warning().opacity(0.48f), 11.0f, Weight::SemiBold));
        }

        if (installed)
        {
            headerBadges.push_back(std::make_shared<PillChip>(
                Upper(Tr("common.installed")), mTheme.ModalText(), mTheme.Success().opacity(0.18f),
                mTheme.Success().opacity(0.45f), 11.0f, Weight::SemiBold));
        }

        if (st->preset && st->preset->composite.has_value())
        {
            headerBadges.push_back(std::make_shared<PillChip>(Upper(Tr("common.composite3")), mTheme.ModalText(),
                                                              mTheme.Elevated(), mTheme.ModalBorder(), 9.5f,
                                                              Weight::SemiBold));
        }
    }

    auto headerTitle = std::make_shared<Text>(mTheme, title, 19.0f, Weight::Title);
    headerTitle->Colour(mTheme.ModalText());
    auto closeCross = std::make_shared<CloseCross>(mTheme);
    closeCross->onClick = [this] { DismissOverlay(); };

    std::vector<Ptr> headerRight;

    if (st->isCommunity)
    {
        auto share = std::make_shared<IconButton>(mTheme, mIcons, "ui-share", IconButton::Look::Boxed);
        share->Size(78.0f, 28.0f).IconSize(12.0f).Label(Tr("common.share"), 11.0f);
        share->Tooltip(Tr("toneSharing.copyShareLink"));
        share->onClick = [this, tone = st->communityTone] { ShareTone(tone); };
        headerRight.push_back(Middle(share));
        headerRight.push_back(HGap(8.0f));
    }

    // A page's one line has its own cross.
    std::vector<Ptr> barControls(headerRight.begin(), headerRight.begin() + (headerRight.empty() ? 0 : 1));
    headerRight.push_back(Middle(closeCross));

    const float headerLeftW = std::max(140.0f, innerW - (st->isCommunity ? 128.0f : 44.0f));
    Ptr badgeWrap = WrapChips(headerBadges, mWide ? headerLeftW : innerW);
    float badgeRowsEst = 1.0f;
    {
        float usedW = 0.0f;

        for (const auto& b : headerBadges)
        {
            const float bw = b ? b->Width() : 0.0f;

            if (usedW > 0.0f && usedW + 6.0f + bw > headerLeftW)
            {
                badgeRowsEst += 1.0f;
                usedW = bw;
            }
            else
            {
                usedW += (usedW > 0.0f ? 6.0f : 0.0f) + bw;
            }
        }
    }

    const float headerH = 74.0f + std::max(0.0f, badgeRowsEst - 1.0f) * 26.0f;
    Ptr headerBand;

    // ── Body sections ──
    std::vector<Ptr> bodyRows;

    if (mWide)
    {
        headerBand = FixedHeight(
            headerH, Pad(20.0f, 12.0f, 14.0f, 10.0f,
                         Row({Stretch(Col({std::move(badgeWrap), VGap(6.0f), FixedHeight(24.0f, Middle(headerTitle))})),
                              HGap(10.0f), Tight(headerRight)})));
    }
    else
    {
        bodyRows = {std::move(badgeWrap), VGap(10.0f)};
    }

    // Full description
    if (!description.empty())
    {
        bodyRows.push_back(std::make_shared<MultiLineText>(description, 12.5f, 8, mTheme.ModalTextSecondary(), innerW));
        bodyRows.push_back(VGap(12.0f));
    }

    // Tags
    if (!tags.empty())
    {
        std::vector<std::shared_ptr<PillChip>> tagChips;

        for (const auto& t : tags)
        {
            if (!t.empty())
            {
                tagChips.push_back(std::make_shared<PillChip>(t, mTheme.ModalTextSecondary(), mTheme.Elevated(),
                                                              mTheme.ModalBorder(), 11.0f, Weight::Medium));
            }
        }

        if (!tagChips.empty())
        {
            bodyRows.push_back(WrapChips(tagChips, innerW));
            bodyRows.push_back(VGap(12.0f));
        }
    }

    // Creator card (with avatar image and bio)
    if (st->isCommunity && (!st->communityTone.creatorName.empty() || !st->communityTone.creatorHandle.empty() ||
                            !st->communityTone.creatorBio.empty()))
    {
        const std::string primary =
            !st->communityTone.creatorName.empty() ? st->communityTone.creatorName : st->communityTone.creatorHandle;
        const std::string secondary =
            (!st->communityTone.creatorName.empty() && !st->communityTone.creatorHandle.empty() &&
             st->communityTone.creatorName != st->communityTone.creatorHandle)
                ? st->communityTone.creatorHandle
                : std::string{};
        const auto avatar =
            !st->communityTone.creatorAvatarUrl.empty() ? RemoteImage(st->communityTone.creatorAvatarUrl) : nullptr;
        bodyRows.push_back(
            std::make_shared<CreatorCard>(mTheme, primary, secondary, st->communityTone.creatorBio, avatar, innerW));
        bodyRows.push_back(VGap(12.0f));
    }

    // Moderation note banner
    if (st->isCommunity && !st->communityTone.moderationNote.empty())
    {
        auto noteText =
            std::make_shared<MultiLineText>(Tr("presets.moderatorNote", {{"note", st->communityTone.moderationNote}}),
                                            11.5f, 4, mTheme.ModalText(), innerW - 24.0f);
        bodyRows.push_back(
            Over(PadXY(12.0f, 10.0f, noteText),
                 el::share(Surface(mTheme.Warning().opacity(0.12f), mTheme.Warning().opacity(0.35f), 6.0f))));
        bodyRows.push_back(VGap(12.0f));
    }

    // Metadata grid (Downloads, Folder, Rating, Favourites, Effects, Scenes, Input Target, Trims)
    {
        std::vector<std::pair<std::string, std::string>> meta;

        if (st->isCommunity)
        {
            if (st->communityTone.downloads >= 0)
            {
                meta.emplace_back(Tr("common.downloads2"), FormatCompactCount(st->communityTone.downloads));
            }

            if (st->communityTone.averageRating.has_value())
            {
                char buf[64];

                if (st->communityTone.ratingCount > 0)
                {
                    std::snprintf(buf, sizeof(buf), "%.1f / 5 (%s)", *st->communityTone.averageRating,
                                  FormatCompactCount(st->communityTone.ratingCount).c_str());
                }
                else
                {
                    std::snprintf(buf, sizeof(buf), "%.1f / 5", *st->communityTone.averageRating);
                }

                meta.emplace_back(Tr("common.rating"), buf);
            }

            if (st->communityTone.favoriteCount > 0)
            {
                meta.emplace_back(Tr("common.favourites"), FormatCompactCount(st->communityTone.favoriteCount));
            }
        }
        else
        {
            if (auto folder = FindPresetFolderPath(mState.presetFolders, st->id); !folder.empty())
            {
                meta.emplace_back(Tr("common.folder"), folder);
            }

            if (localFav)
            {
                meta.emplace_back(Tr("common.favourite"), Tr("presets.yes"));
            }
        }

        if (st->preset)
        {
            const auto& activeGraph =
                !scenes.empty() ? scenes[static_cast<std::size_t>(st->selectedSceneIndex)].graph : st->preset->graph;
            meta.emplace_back(Tr("common.effects"), std::to_string(CountGraphEffects(activeGraph)));

            if (scenes.size() > 1)
            {
                meta.emplace_back(Tr("common.scenes"), std::to_string(scenes.size()));
            }

            if (st->preset->designedPeakInputDbfs.has_value())
            {
                char buf[32];
                std::snprintf(buf, sizeof(buf), "%.1f dBFS", *st->preset->designedPeakInputDbfs);
                meta.emplace_back(Tr("presets.inputTarget"), buf);
            }

            if (std::abs(st->preset->global.inputTrim) >= 0.05)
            {
                char buf[32];
                std::snprintf(buf, sizeof(buf), "%+.1f dB", st->preset->global.inputTrim);
                meta.emplace_back(Tr("presets.inputTrim"), buf);
            }

            if (std::abs(st->preset->global.outputTrim) >= 0.05)
            {
                char buf[32];
                std::snprintf(buf, sizeof(buf), "%+.1f dB", st->preset->global.outputTrim);
                meta.emplace_back(Tr("presets.outputTrim"), buf);
            }
        }

        if (!meta.empty())
        {
            bodyRows.push_back(BuildMetaGrid(mTheme, meta, innerW));
            bodyRows.push_back(VGap(14.0f));
        }

        // The player's own rating: the one place it is set.
        if (!st->isCommunity)
        {
            auto label = std::make_shared<Text>(mTheme, Tr("common.rating"), 11.0f, Weight::SemiBold);
            label->Colour(mTheme.ModalTextMuted());
            label->Fixed(true);
            auto stars = std::make_shared<StarRating>(mTheme, guitarfx::uiclient::PresetRating(mState, st->id));
            stars->onRate = [this, id = st->id](int rating) { mSession.Commands().SetPresetRating(id, rating); };
            bodyRows.push_back(Row({Middle(label), HGap(10), stars, Stretch()}));
            bodyRows.push_back(VGap(14.0f));
        }
    }

    // Signal Chain section header + Scene tabs
    {
        auto secTitle = std::make_shared<Text>(mTheme, Tr("common.signalChainCaps"), 11.0f, Weight::SemiBold);
        secTitle->Colour(mTheme.ModalTextMuted());
        std::vector<Ptr> headerRow{Middle(secTitle), Stretch()};

        if (scenes.size() > 1)
        {
            for (std::size_t i = 0; i < scenes.size(); ++i)
            {
                const bool active = static_cast<int>(i) == st->selectedSceneIndex;
                auto tab = std::make_shared<IconButton>(mTheme, mIcons, "",
                                                        active ? IconButton::Look::Accent : IconButton::Look::Boxed);
                const float w =
                    std::max(64.0f, MeasureTextWidth(scenes[i].title, Font(Weight::SemiBold).size(11.0f)) + 20.0f);
                tab->Size(w, 24.0f).Label(scenes[i].title, 11.0f).Lit(active);
                tab->onClick = [this, st, idx = static_cast<int>(i), sceneId = scenes[i].id] {
                    if (st->selectedSceneIndex == idx)
                    {
                        return;
                    }

                    st->selectedSceneIndex = idx;

                    if ((st->isCommunity && mSession.Tones().PreviewItemId() == st->id) ||
                        (!st->isCommunity && mState.activePresetId == st->id))
                    {
                        mSession.Commands().SelectScene(sceneId);
                    }

                    ShowPresetDetailModal();
                };

                if (i > 0)
                {
                    headerRow.push_back(HGap(6.0f));
                }

                headerRow.push_back(Middle(tab));
            }
        }

        bodyRows.push_back(FixedHeight(26.0f, Row(headerRow)));
        bodyRows.push_back(VGap(8.0f));
    }

    // Signal Chain render
    if (st->loadingPreset)
    {
        auto msg = std::make_shared<Text>(mTheme, Tr("presets.loadingSignalChain"), 12.0f, Weight::Medium);
        msg->Colour(mTheme.ModalTextMuted());
        bodyRows.push_back(FixedHeight(96.0f, Over(Middle(Row({Stretch(), msg, Stretch()})),
                                                   el::share(Surface(mTheme.Panel(), mTheme.Border(), 10.0f)))));
    }
    else if (!st->loadError.empty())
    {
        auto msg = std::make_shared<Text>(mTheme, st->loadError, 12.0f, Weight::Medium);
        msg->Colour(mTheme.Error());
        bodyRows.push_back(FixedHeight(76.0f, Over(Middle(Row({Stretch(), msg, Stretch()})),
                                                   el::share(Surface(mTheme.Panel(), mTheme.Border(), 10.0f)))));
    }
    else if (st->preset)
    {
        const auto& graph =
            !scenes.empty() ? scenes[static_cast<std::size_t>(st->selectedSceneIndex)].graph : st->preset->graph;
        bodyRows.push_back(
            BuildReadOnlyChain(graph, /*showMissingBadges=*/!st->isCommunity, st->resourceNames, st->blendNames));
    }

    // Models, IRs & Resources summary
    if (st->preset)
    {
        std::set<std::string> seen;
        std::vector<std::shared_ptr<ResourceChip>> resChips;

        for (const auto& scene : scenes)
        {
            for (const auto& node : scene.graph.nodes)
            {
                if (const auto bit = node.config.find("blendId"); bit != node.config.end() && !bit->second.empty())
                {
                    const std::string key = "blend:" + bit->second;

                    if (seen.insert(key).second)
                    {
                        std::string bName = bit->second;
                        bool foundLocal = false;

                        for (const auto& b : mState.blends)
                        {
                            if (b.id == bit->second && !b.name.empty())
                            {
                                bName = b.name;
                                foundLocal = true;
                                break;
                            }
                        }

                        if (!foundLocal)
                        {
                            if (const auto it = st->blendNames.find(bit->second); it != st->blendNames.end())
                            {
                                bName = it->second;
                            }
                        }

                        const bool missing = !st->isCommunity && !foundLocal;
                        const std::string status =
                            foundLocal ? std::string{} : (missing ? Tr("common.missing") : Tr("presets.included"));
                        resChips.push_back(
                            std::make_shared<ResourceChip>(mTheme, Tr("common.blend"), bName, status, missing, innerW));
                    }
                }

                const auto* type = mState.FindEffectType(node.type);

                for (const auto& ref : node.resources)
                {
                    if (ref.resourceId.empty() && ref.filePath.empty())
                    {
                        continue;
                    }

                    const std::string rType = !ref.resourceType.empty()
                                                  ? ref.resourceType
                                                  : (type ? type->resourceType : std::string{"resource"});
                    const std::string rId =
                        !ref.resourceId.empty() ? ref.resourceId : guitarfx::util::PathToUtf8(ref.filePath);
                    const std::string key = rType + ":" + rId;

                    if (!seen.insert(key).second)
                    {
                        continue;
                    }

                    std::string rName = rId;
                    const auto* lib =
                        !ref.resourceId.empty() ? FindLibraryResource(mState, rType, ref.resourceId) : nullptr;

                    if (lib != nullptr && !lib->name.empty())
                    {
                        rName = lib->name;
                    }
                    else if (const auto it = st->resourceNames.find(rId); it != st->resourceNames.end())
                    {
                        rName = it->second;
                    }

                    std::string status;
                    bool missing = false;

                    if (!st->isCommunity)
                    {
                        if (lib == nullptr || lib->fileMissing)
                        {
                            status = Tr("common.missing");
                            missing = true;
                        }
                    }
                    else if (st->remoteResourceNames.count(rId) > 0)
                    {
                        status = (lib != nullptr && !lib->fileMissing) ? Tr("presets.inLibrary") : "Tone3000";
                    }
                    else if (st->bundledResourceIds.count(rId) > 0)
                    {
                        status = Tr("presets.bundled");
                    }

                    resChips.push_back(std::make_shared<ResourceChip>(mTheme, ResourceKindLabel(rType), rName, status,
                                                                      missing, innerW));
                }
            }
        }

        if (!resChips.empty())
        {
            bodyRows.push_back(VGap(14.0f));
            auto resTitle =
                std::make_shared<Text>(mTheme, TrUpper("presets.modelsIrsResources"), 11.0f, Weight::SemiBold);
            resTitle->Colour(mTheme.ModalTextMuted());
            bodyRows.push_back(FixedHeight(20.0f, Middle(resTitle)));
            bodyRows.push_back(VGap(8.0f));
            bodyRows.push_back(WrapResourceChips(resChips, innerW));
        }
    }

    // ── Footer Left: Compact Demo Audio controls that audition through the viewed preset & scene ──
    Ptr footerLeft;

    if (const auto* clip = SelectedDemoClip())
    {
        const bool demoPlaying = mState.demo.playing;
        const bool repeat = mDemoRepeat;

        auto startDemoClip = [this] {
            if (const auto* c = SelectedDemoClip())
            {
                if (c->takeId.empty())
                {
                    mSession.Commands().PreviewDemoClip(c->id, mDemoRepeat);
                }
                else
                {
                    mSession.Commands().PreviewRiff(c->takeId);
                }
            }
        };

        auto auditionAndPlay = [this, st, selectedSceneId, startDemoClip] {
            if (st->isCommunity)
            {
                if (mSession.Tones().PreviewItemId() == st->id)
                {
                    if (!selectedSceneId.empty() && selectedSceneId != mState.activeSceneId)
                    {
                        mSession.Commands().SelectScene(selectedSceneId);
                    }

                    startDemoClip();
                }
                else
                {
                    PreviewToneWithConfirm(st->communityTone, selectedSceneId,
                                           [alive = std::weak_ptr<bool>(mAlive), startDemoClip](bool ok) {
                                               if (ok && alive.lock())
                                               {
                                                   startDemoClip();
                                               }
                                           });
                }
            }
            else
            {
                if (mState.activePresetId != st->id)
                {
                    KeepChangesThen([this, id = st->id, selectedSceneId, startDemoClip] {
                        mSession.Commands().LoadPreset(id, selectedSceneId);
                        startDemoClip();
                    });
                    return;
                }

                if (!selectedSceneId.empty() && selectedSceneId != mState.activeSceneId)
                {
                    mSession.Commands().SelectScene(selectedSceneId);
                }

                startDemoClip();
            }
        };

        const float pickerW = std::clamp(innerW - 500.0f, 110.0f, 180.0f);

        auto demoLabel = std::make_shared<Text>(mTheme, TrUpper("common.demoAudio"), 11.0f, Weight::SemiBold);
        demoLabel->Colour(mTheme.ModalTextMuted()).Fixed(true).Tracking(0.05f);

        auto clipPicker = std::make_shared<PickerField>(mTheme, mIcons);
        clipPicker->Set(clip->title);
        clipPicker->AccessName(Tr("presets.demoAudioClip"));
        clipPicker->Tooltip(Tr("presets.selectDemoAudioClip"));
        clipPicker->onClick = [this, weak = std::weak_ptr<PickerField>(clipPicker), auditionAndPlay] {
            const auto btn = weak.lock();

            if (!btn)
            {
                return;
            }

            const auto* cur = SelectedDemoClip();
            std::vector<MenuItem> items;

            for (const auto* list : DemoClipLists())
            {
                if (list == &mState.demo.riffClips && !list->empty())
                {
                    items.push_back({Tr("common.favouriteRiffs"), false, true, {}});
                }

                for (const auto& c : *list)
                {
                    items.push_back(
                        {c.title, cur != nullptr && cur->id == c.id, false, [this, id = c.id, auditionAndPlay] {
                             mSession.Client().MutableState().appSettings[kDemoClipSetting] = id;
                             mSession.Commands().SetSetting(kDemoClipSetting, id);

                             if (mState.demo.playing)
                             {
                                 mSession.Commands().StopDemo();
                                 auditionAndPlay();
                             }
                         }});
                }
            }

            OpenDropdown(btn->Bounds(), std::move(items), 210.0f, true);
        };

        auto playBtn =
            std::make_shared<IconButton>(mTheme, mIcons, demoPlaying ? "ui-stop" : "ui-play", IconButton::Look::Chip);
        playBtn->Size(32.0f, 32.0f).IconSize(12.0f).Lit(demoPlaying);
        playBtn->Tooltip(demoPlaying ? Tr("common.stopDemoAudio") : Tr("presets.playDemoAudioThroughThis"));
        playBtn->onClick = [this, auditionAndPlay] {
            if (mState.demo.playing)
            {
                mSession.Commands().StopDemo();
            }
            else
            {
                auditionAndPlay();
            }
        };

        auto repeatBtn = std::make_shared<IconButton>(mTheme, mIcons, "ui-loop", IconButton::Look::Chip);
        repeatBtn->Size(32.0f, 32.0f).IconSize(13.0f).Lit(repeat);
        repeatBtn->Tooltip(Tr("common.repeatDemoAudio"));
        repeatBtn->onClick = [this] { SetDemoRepeat(!mDemoRepeat); };

        footerLeft = Row({Middle(demoLabel), HGap(8.0f), Middle(FixedWidth(pickerW, clipPicker)), HGap(6.0f),
                          Middle(playBtn), HGap(4.0f), Middle(repeatBtn), Stretch()});
    }

    // ── Footer Right Actions ──
    constexpr float kFooterBtnH = 32.0f;
    std::vector<Ptr> actions;

    if (st->isCommunity)
    {
        auto previewBtn = std::make_shared<IconButton>(
            mTheme, mIcons, previewing && !previewLoading ? "ui-stop" : "ui-play", IconButton::Look::Chip);
        const std::string previewLabel = previewLoading
                                             ? Tr("common.previewing2")
                                             : (previewing ? Tr("common.previewingStop") : Tr("common.preview"));
        previewBtn->Size(previewing ? 136.0f : 92.0f, kFooterBtnH)
            .IconSize(12.0f)
            .Label(previewLabel, metrics::kSmallText)
            .Lit(previewing);
        previewBtn->Disabled(previewLoading);
        previewBtn->Tooltip(previewing ? Tr("presets.stopPreviewAndRestoreYour")
                                       : Tr("toneSharing.temporarilyLoadThisPresetWithout"));
        previewBtn->onClick = [this, st, previewing, selectedSceneId] {
            if (previewing)
            {
                if (mState.demo.playing)
                {
                    mSession.Commands().StopDemo();
                }

                mSession.Tones().StopPreview();
            }
            else
            {
                PreviewToneWithConfirm(st->communityTone, selectedSceneId);
            }
        };
        actions.push_back(previewBtn);

        auto installBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
        installBtn->Size(96.0f, kFooterBtnH)
            .Label(installed ? Tr("common.installed") : (installing ? Tr("common.downloading") : Tr("common.download")),
                   metrics::kSmallText)
            .Ink(mTheme.OnAccent())
            .Disabled(installed || installing);
        installBtn->onClick = [this, tone = st->communityTone] { mSession.Tones().Install(tone); };
        actions.push_back(installBtn);
    }
    else
    {
        auto favBtn = std::make_shared<IconButton>(mTheme, mIcons, localFav ? "ui-heart-filled" : "ui-heart",
                                                   IconButton::Look::Chip);
        favBtn->Size(100.0f, kFooterBtnH)
            .IconSize(13.0f)
            .Label(localFav ? Tr("common.favourited") : Tr("common.favourite"), metrics::kSmallText)
            .Lit(localFav);
        favBtn->onClick = [this, id = st->id, localFav] { mSession.Commands().SetPresetFavorite(id, !localFav); };
        actions.push_back(favBtn);

        auto loadBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
        loadBtn->Size(96.0f, kFooterBtnH)
            .Label(localActive ? Tr("common.loaded") : Tr("common.loadPreset"), metrics::kSmallText)
            .Ink(mTheme.OnAccent())
            .Disabled(localActive);
        loadBtn->onClick = [this, id = st->id, selectedSceneId] {
            KeepChangesThen([this, id, selectedSceneId] {
                mSession.Commands().LoadPreset(id, selectedSceneId);

                if (mWide || (mOverlay && mOverlay == mPresetDetailOverlay))
                {
                    DismissOverlay();
                }
            });
        };
        actions.push_back(loadBtn);
    }

    auto closeBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Chip);
    closeBtn->Size(76.0f, kFooterBtnH).Label(Tr("common.close"), metrics::kSmallText);
    closeBtn->onClick = [this] { DismissOverlay(); };
    actions.push_back(closeBtn);

    mPresetDetailSignature = PresetDetailSignature();

    if (!mWide)
    {
        actions.pop_back(); // the cross is enough

        // The demo's controls and the buttons in one line where they fit, else in two.
        const bool twoRows = footerLeft != nullptr && area.width() < 600.0f;
        std::vector<Ptr> buttons;

        for (auto& action : actions)
        {
            buttons.push_back(HGap(8.0f));
            buttons.push_back(Middle(std::move(action)));
        }

        std::vector<Ptr> foot;

        if (twoRows)
        {
            buttons.insert(buttons.begin(), Stretch());
            foot = {FixedHeight(40.0f, Row({footerLeft})), FixedHeight(40.0f, Row(std::move(buttons))), VGap(4.0f)};
        }
        else
        {
            buttons.insert(buttons.begin(), footerLeft ? Stretch(Middle(std::move(footerLeft))) : Stretch());
            foot = {FixedHeight(kDialogPageFooterHeight, Row(std::move(buttons)))};
        }

        return PlacePage(Col({BuildDialogPageBar(title, std::move(barControls)),
                              Pad(kDialogPagePadX, 0.0f, 4.0f, 0.0f,
                                  KeptVScroll(Pad(0.0f, 10.0f, 10.0f, 12.0f, Col(bodyRows)), st->bodyScroll)),
                              FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>())),
                              Pad(kDialogPagePadX, 0.0f, kDialogPagePadX, 0.0f, Col(std::move(foot)))}));
    }

    const float clampedH = std::min(dialogH, std::max(240.0f, view.y - (view.y < 560.0f ? 16.0f : 40.0f)));
    const float clampedW = std::min(dialogW, std::max(280.0f, view.x - 32.0f));
    const bool stackedFooter = footerLeft != nullptr && clampedW < 680.0f;
    const float footerH = stackedFooter ? (kDialogFooterHeight + 40.0f) : kDialogFooterHeight;

    Ptr footerBand;

    if (stackedFooter)
    {
        std::vector<Ptr> actionRow{Stretch()};

        for (std::size_t i = 0; i < actions.size(); ++i)
        {
            if (i > 0)
            {
                actionRow.push_back(HGap(8.0f));
            }

            actionRow.push_back(Middle(std::move(actions[i])));
        }

        footerBand = FixedHeight(footerH, Pad(16.0f, 8.0f, 16.0f, 8.0f,
                                              Col({FixedHeight(36.0f, Middle(std::move(footerLeft))), VGap(6.0f),
                                                   FixedHeight(36.0f, Row(std::move(actionRow)))})));
    }
    else
    {
        std::vector<Ptr> footerRow{footerLeft ? Stretch(Middle(std::move(footerLeft))) : Stretch()};

        for (auto& action : actions)
        {
            footerRow.push_back(HGap(10.0f));
            footerRow.push_back(Middle(std::move(action)));
        }

        footerBand = FixedHeight(footerH, Pad(20.0f, 0.0f, 20.0f, 0.0f, Row(std::move(footerRow))));
    }

    std::vector<Ptr> column{
        std::move(headerBand),
        Pad(20.0f, 16.0f, 10.0f, 16.0f, KeptVScroll(Pad(0.0f, 0.0f, 10.0f, 0.0f, Col(bodyRows)), st->bodyScroll)),
        std::move(footerBand),
    };

    return PlaceCard(Over(Col(column), std::make_shared<DetailsDialogFace>(mTheme, headerH, footerH)), clampedW,
                     clampedH);
}
} // namespace nanoq::ui
