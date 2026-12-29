// "Preview at panel size" (core/ui/ts/layoutDesigner/sizePreview.ts): draws the draft layout
// inside a framed viewport of Narrow / Laptop / Desktop / Large panel dimensions using the real
// scaling rules (ComputeLayoutScale) and reports the drawn scale and rendition copies chosen.

#include "ui/effects/LayoutEditor.h"

#include "ui/UiText.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"
#include "uiclient/EffectLayouts.h"

#include <algorithm>
#include <cmath>
#include <cstdio>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
struct PreviewPanelPreset
{
    const char* nameKey;
    float width;
    float height;
};

const auto& PreviewPanels()
{
    static const PreviewPanelPreset kPanels[] = {
        {"layouts.narrow", 360.0f, 480.0f},
        {"layouts.laptop", 760.0f, 520.0f},
        {"layouts.desktop", 1200.0f, 700.0f},
        {"layouts.large", 1800.0f, 1000.0f},
    };
    return kPanels;
}

/// A fixed-size panel frame showing how the scaled layout sits inside the panel dimensions.
class SizePreviewFrame final : public el::element
{
  public:
    SizePreviewFrame(const Theme& theme, Ptr subject, float panelW, float panelH, float drawnW, float drawnH,
                     bool alignStart)
        : mTheme(theme), mSubject(std::move(subject)), mPanelW(panelW), mPanelH(panelH), mDrawnW(drawnW),
          mDrawnH(drawnH), mAlignStart(alignStart)
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mPanelW, mPanelH}, {mPanelW, mPanelH}};
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;

        cnv.fill_style(mTheme.Background());
        cnv.fill_round_rect(b, 8.0f);

        if (mSubject)
        {
            auto state = cnv.new_state();
            cnv.begin_path();
            cnv.add_round_rect(b.inset(1.0f, 1.0f), 7.0f);
            cnv.clip();

            const float pad = 12.0f;
            const float availW = std::max(1.0f, b.width() - pad * 2.0f);
            const float x = mAlignStart ? (b.left + pad) : (b.left + pad + std::max(0.0f, (availW - mDrawnW) * 0.5f));
            const float y = b.top + pad;
            const el::rect subjectRect{x, y, x + mDrawnW, y + mDrawnH};
            el::context sctx{ctx.view, ctx.canvas, mSubject.get(), subjectRect};
            mSubject->layout(sctx);
            mSubject->draw(sctx);
        }

        cnv.stroke_style(mTheme.BorderStrong());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 8.0f);
    }

  private:
    const Theme& mTheme;
    Ptr mSubject;
    float mPanelW, mPanelH, mDrawnW, mDrawnH;
    bool mAlignStart;
};
} // namespace

void Shell::CloseLayoutSizePreview()
{
    if (mLayoutEditor && mLayoutEditor->sizePreviewOpen)
    {
        mLayoutEditor->sizePreviewOpen = false;
        CloseOverlay();
    }
}

void Shell::OpenLayoutSizePreview()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    CommitLayoutField();
    st->sizePreviewOpen = true;
    const int idx = std::clamp(st->sizePreviewPreset, 0, 3);
    const auto& preset = PreviewPanels()[idx];
    const auto layout = ParseEffectLayout(st->draft);
    const float availW = std::max(1.0f, preset.width - 24.0f);
    const float availH = std::max(1.0f, preset.height - 24.0f);
    const auto scaleRes =
        ComputeLayoutScale(layout.dimensions.width, layout.dimensions.height, availW, availH, layout.scaling);
    const double scale = scaleRes.scale;
    const float drawnW = static_cast<float>(std::max(1.0, std::round(layout.dimensions.width * scale)));
    const float drawnH = static_cast<float>(std::max(1.0, std::round(layout.dimensions.height * scale)));
    const bool alignStart = layout.scaling && layout.scaling->align == "start";

    auto input = LayoutEditorView(layout, scale);
    input.drawnScale = scale; // small text held to a readable size, as the panel holds it
    auto parts = BuildLayoutView(mTheme, *mLayoutImages, input, LayoutActions{});

    // Report scale + which smaller rendition copies would be chosen at this panel size.
    const double dpr = std::max(1.0, static_cast<double>(mLayoutImages ? mLayoutImages->PixelRatio() : 1.0f));
    char ratio[16];
    std::snprintf(ratio, sizeof(ratio), "%.2g", dpr);
    std::string copies;

    for (const auto& imageId : LayoutImageIds(layout))
    {
        if (const auto it = mState.layouts.images.find(imageId); it != mState.layouts.images.end())
        {
            if (const int edge = ChooseLayoutRendition(it->second, drawnW, dpr); edge > 0)
            {
                const std::string name = it->second.fileName.empty() ? imageId : it->second.fileName;
                copies +=
                    (copies.empty() ? "" : ", ") + std::string(Tr("layouts.atPx", {{"name", name}, {"edge", edge}}));
            }
        }
    }

    const std::string report =
        Tr("layouts.drawnAtOnAScreen",
           {{"scale", static_cast<int>(std::round(scale * 100.0))},
            {"pixelRatio", std::string(ratio)},
            {"count", copies.empty() ? std::string() : std::string(Tr("layouts.copies", {{"copies", copies}}))}});

    // Preset bar.
    std::vector<Ptr> presetRow;

    for (int i = 0; i < 4; ++i)
    {
        char cap[48];
        std::snprintf(cap, sizeof(cap), "%s (%d\xC3\x97%d)", Tr(PreviewPanels()[i].nameKey),
                      static_cast<int>(PreviewPanels()[i].width), static_cast<int>(PreviewPanels()[i].height));
        auto btn = std::make_shared<IconButton>(mTheme, mIcons, "",
                                                i == idx ? IconButton::Look::Primary : IconButton::Look::Boxed);
        btn->Size(MeasureTextWidth(cap, Font(Weight::Medium).size(11.0f)) + 16.0f, 28.0f).Label(cap, 11.0f);
        btn->onClick = [this, i] {
            if (mLayoutEditor)
            {
                mLayoutEditor->sizePreviewPreset = i;
                OpenLayoutSizePreview();
            }
        };
        presetRow.push_back(Middle(btn));
        presetRow.push_back(HGap(6));
    }

    presetRow.push_back(Stretch());

    auto reportText = std::make_shared<Text>(mTheme, report, 11.5f);
    reportText->Colour(mTheme.ModalTextSecondary());

    auto frame = std::make_shared<SizePreviewFrame>(mTheme, std::move(parts.element), preset.width, preset.height,
                                                    drawnW, drawnH, alignStart);
    auto body = Col({FixedHeight(32.0f, Row(std::move(presetRow))), VGap(6), FixedHeight(20.0f, Middle(reportText)),
                     VGap(10), Stretch(VScroll(HScroll(Pad(4, 4, 4, 4, Row({Stretch(), frame, Stretch()})))))});

    const auto viewSize = ViewSize();
    DialogParts dialog;
    dialog.title = Tr("layouts.previewAtPanelSize2");
    dialog.body = std::move(body);
    dialog.actions = {DialogButton(Tr("common.close"), [this] { CloseLayoutSizePreview(); }, false)};
    dialog.onClose = [this] { CloseLayoutSizePreview(); };
    dialog.width = std::clamp(viewSize.x - 48.0f, 520.0f, 1280.0f);
    dialog.height = std::clamp(viewSize.y - 48.0f, 420.0f, 820.0f);
    dialog.stretch = true;
    ShowDialog(std::move(dialog));
}
} // namespace nanoq::ui
