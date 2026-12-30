#pragma once

// The look: the colours the web UI's CSS defines (the same generated tokens Soundshed Guitar
// Nano uses, so a theme looks the same in every product), as Elements colours, plus the
// measurements the views share.

#include "uiclient/ThemeControls.generated.h"
#include "uiclient/ThemeTokens.generated.h"

#include <elements.hpp>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <memory>
#include <string>
#include <string_view>
#include <vector>

namespace nanoq::ui
{
namespace el = cycfi::elements;
class Images;

/// The active theme's colours. Any theme the web UI lists (core/ui/ts/themes.ts); an unknown
/// name is dark, as the web UI normalises it.
class Theme
{
  public:
    void Set(const std::string& name);

    [[nodiscard]] std::string_view Name() const noexcept
    {
        return mInfo->id;
    }

    /// The light themes: Light and the two Studio themes.
    [[nodiscard]] bool IsLight() const noexcept
    {
        return !mInfo->dark;
    }

    [[nodiscard]] static el::color Argb(std::uint32_t value) noexcept
    {
        return el::rgba(static_cast<std::uint8_t>(value >> 16), static_cast<std::uint8_t>(value >> 8),
                        static_cast<std::uint8_t>(value), static_cast<std::uint8_t>(value >> 24));
    }

    /// The other way: a colour as 0xAARRGGBB.
    [[nodiscard]] static std::uint32_t ArgbOf(el::color c) noexcept
    {
        const auto channel = [](float v) {
            return static_cast<std::uint32_t>(std::lround(std::clamp(v, 0.0f, 1.0f) * 255.0f));
        };
        return channel(c.alpha) << 24 | channel(c.red) << 16 | channel(c.green) << 8 | channel(c.blue);
    }

    [[nodiscard]] el::color Accent() const noexcept
    {
        return Argb(T().accent);
    }

    /// --color-accent-dark: the foot of an accent gradient and its edge.
    [[nodiscard]] el::color AccentDark() const noexcept
    {
        return Argb(T().accentDark);
    }

    /// --color-accent-hover.
    [[nodiscard]] el::color AccentHover() const noexcept
    {
        return Argb(T().accentHover);
    }

    [[nodiscard]] el::color Background() const noexcept
    {
        return Argb(T().bgPrimary);
    }

    [[nodiscard]] el::color Bar() const noexcept
    {
        return Argb(T().bgSecondary);
    }

    [[nodiscard]] el::color Panel() const noexcept
    {
        return Argb(T().bgPanel);
    }

    [[nodiscard]] el::color Card() const noexcept
    {
        return Argb(T().bgCard);
    }

    [[nodiscard]] el::color Elevated() const noexcept
    {
        return Argb(T().bgElevated);
    }

    [[nodiscard]] el::color Input() const noexcept
    {
        return Argb(T().bgInput);
    }

    [[nodiscard]] el::color Text() const noexcept
    {
        return Argb(T().textPrimary);
    }

    [[nodiscard]] el::color TextSecondary() const noexcept
    {
        return Argb(T().textSecondary);
    }

    [[nodiscard]] el::color TextMuted() const noexcept
    {
        return Argb(T().textMuted);
    }

    [[nodiscard]] el::color Border() const noexcept
    {
        return Argb(T().borderLight);
    }

    [[nodiscard]] el::color BorderStrong() const noexcept
    {
        return Argb(T().borderMedium);
    }

    [[nodiscard]] el::color Success() const noexcept
    {
        return Argb(T().success);
    }

    [[nodiscard]] el::color Error() const noexcept
    {
        return Argb(T().error);
    }

    [[nodiscard]] el::color Warning() const noexcept
    {
        return Argb(T().warning);
    }

    [[nodiscard]] el::color Tertiary() const noexcept
    {
        return Argb(T().bgTertiary);
    }

    [[nodiscard]] el::color Footer() const noexcept
    {
        return Argb(T().bgFooter);
    }

    [[nodiscard]] el::color Header() const noexcept
    {
        return Argb(T().bgHeader);
    }

    /// The standalone window's frame on Windows 11 (--window-border, else the line under the
    /// web UI's header): set off from the caption so the window's edge shows on a dark desktop.
    [[nodiscard]] el::color WindowBorder() const noexcept
    {
        return Argb(T().windowBorder);
    }

    [[nodiscard]] el::color TextOnDark() const noexcept
    {
        return Argb(T().textOnDark);
    }

    [[nodiscard]] el::color TextOnDarkSecondary() const noexcept
    {
        return Argb(T().textOnDarkSecondary);
    }

    [[nodiscard]] el::color ControlBorder() const noexcept
    {
        return Argb(T().controlBorder);
    }

    [[nodiscard]] el::color KnobRingStart() const noexcept
    {
        return Argb(T().knobRingStart);
    }

    [[nodiscard]] el::color KnobRingEnd() const noexcept
    {
        return Argb(T().knobRingEnd);
    }

    // The response plots (the web UI's --eq-curve-* properties).
    [[nodiscard]] el::color PlotGrid() const noexcept
    {
        return Argb(T().eqCurveGrid);
    }

    [[nodiscard]] el::color PlotCurve() const noexcept
    {
        return Argb(T().eqCurveResponse);
    }

    [[nodiscard]] el::color PlotHandleStroke() const noexcept
    {
        return Argb(T().eqCurveHandleStroke);
    }

    [[nodiscard]] el::color PlotSpectrumTop() const noexcept
    {
        return Argb(T().eqCurveSpectrumFillTop);
    }

    [[nodiscard]] el::color PlotSpectrumBottom() const noexcept
    {
        return Argb(T().eqCurveSpectrumFillBottom);
    }

    [[nodiscard]] el::color PlotSpectrumLine() const noexcept
    {
        return Argb(T().eqCurveSpectrumLine);
    }

    [[nodiscard]] el::color KnobRingTrack() const noexcept
    {
        return Argb(T().knobRingTrack);
    }

    [[nodiscard]] el::color ToggleBg() const noexcept
    {
        return Argb(T().toggleBg);
    }

    /// A raised surface, the web UI's --bg-surface: a chain block's lower half, a frame's well.
    [[nodiscard]] el::color Surface() const noexcept
    {
        return Argb(T().bgSurface);
    }

    // A button's face and outline (--button-bg, --button-border).
    [[nodiscard]] el::color ButtonBg() const noexcept
    {
        return Argb(T().buttonBg);
    }

    [[nodiscard]] el::color ButtonBorder() const noexcept
    {
        return Argb(T().buttonBorder);
    }

    // The effect panel's title and its values (--effect-shell-title-ink, --effect-shell-value-ink).
    [[nodiscard]] el::color EffectTitleInk() const noexcept
    {
        return Argb(T().effectShellTitleInk);
    }

    [[nodiscard]] el::color EffectValueInk() const noexcept
    {
        return Argb(T().effectShellValueInk);
    }

    /// A favourite's heart (--color-preset-favorite): the accent only on Dark.
    [[nodiscard]] el::color PresetFavorite() const noexcept
    {
        return Argb(T().presetFavorite);
    }

    /// Save with changes to keep, on a theme's own key (--preset-unsaved-ink and -border): the
    /// legend and rim its web UI lights it in, the error red where the theme names none.
    [[nodiscard]] el::color PresetUnsavedInk() const noexcept
    {
        return Argb(T().presetUnsavedInk);
    }

    [[nodiscard]] el::color PresetUnsavedBorder() const noexcept
    {
        return Argb(T().presetUnsavedBorder);
    }

    /// How the theme draws the effect editor's controls: a knob's face, pointer and picture, a
    /// switch, the tabs, a group's box, a control's label and value (ControlSkin.h draws them).
    [[nodiscard]] const guitarfx::uiclient::theme::ControlSkin& Controls() const noexcept
    {
        return guitarfx::uiclient::theme::FindControlSkin(mInfo->id);
    }

    /// The artwork the controls draw (a theme's knob picture), from the shell's image cache; null
    /// until the shell gives it one, or when the picture is missing.
    [[nodiscard]] std::shared_ptr<cycfi::artist::image> Picture(std::string_view relativePath) const;

    /// Every picture the theme draws (its knob's, and its backgrounds'), for the shell to decode
    /// ahead of the first redraw that needs them (Images::Prefetch).
    [[nodiscard]] std::vector<std::string> Pictures() const;

    /// Where Picture reads from: the shell's cache, for its lifetime (null to let go of it).
    void UseImages(Images* images) noexcept
    {
        mImages = images;
    }

    /// The Scale Guide's colours (the web UI's --sg-* properties, core/ui/css/scale-guide.css).
    struct ScaleGuideColours
    {
        el::color surface, fret, nut, capo, openSlot, dotFill, dotEdge, dotText, dimFill, dimText, boxLine, boxDot,
            boxText;
    };

    [[nodiscard]] ScaleGuideColours ScaleGuide() const noexcept
    {
        const auto& t = T();
        return {Argb(t.sgSurface), Argb(t.sgFret),    Argb(t.sgNut),     Argb(t.sgCapo),    Argb(t.sgOpenSlot),
                Argb(t.sgDotFill), Argb(t.sgDotEdge), Argb(t.sgDotText), Argb(t.sgDimFill), Argb(t.sgDimText),
                Argb(t.sgBoxLine), Argb(t.sgBoxDot),  Argb(t.sgBoxText)};
    }

    // A dialog's colours (the web UI's --modal-*): its body, the raised header and footer bands,
    // the outline and the rules, and its three weights of text.
    [[nodiscard]] el::color ModalBg() const noexcept
    {
        return Argb(T().modalBg);
    }

    [[nodiscard]] el::color ModalRaised() const noexcept
    {
        return Argb(T().modalBgRaised);
    }

    [[nodiscard]] el::color ModalBorder() const noexcept
    {
        return Argb(T().modalBorder);
    }

    [[nodiscard]] el::color ModalRule() const noexcept
    {
        return Argb(T().modalBorderMedium);
    }

    [[nodiscard]] el::color ModalText() const noexcept
    {
        return Argb(T().modalText);
    }

    [[nodiscard]] el::color ModalTextSecondary() const noexcept
    {
        return Argb(T().modalTextSecondary);
    }

    [[nodiscard]] el::color ModalTextMuted() const noexcept
    {
        return Argb(T().modalTextMuted);
    }

    /// The accent as a fill. On the dark themes the token is a bright orange that glares as a
    /// block of colour, so fills take it a fifth of the way into the panel colour.
    [[nodiscard]] el::color AccentFill() const noexcept;

    /// Text and icons on AccentFill(): white where it passes WCAG AA (4.5:1), else near-black.
    [[nodiscard]] el::color OnAccent() const noexcept;

    /// The accent tinted into a surface: the playing scene, the loaded preset.
    [[nodiscard]] el::color AccentTint() const noexcept;

    /// Text and icons on the chrome (bars, pills, chips): the dark themes' near-white, the light
    /// theme's ink. TextOnDark() is near-white in every theme, so on a light surface it vanishes.
    [[nodiscard]] el::color Ink() const noexcept
    {
        return IsLight() ? Text() : TextOnDark();
    }

    /// `dark` on the Dark theme, a colour measured from the Dark web UI for a part no token carries
    /// yet; on every other theme `token`, that theme's own colour for the part. Vintage, Stage and
    /// Eleven draw in their palettes this way instead of in Dark's colours.
    [[nodiscard]] el::color DarkOr(el::color dark, el::color token) const noexcept
    {
        return mInfo->tokens == &guitarfx::uiclient::theme::kDark ? dark : token;
    }

    /// `dark` on the dark themes and `light` on the light ones: for shades no theme colours (a
    /// plot's backdrop, the shading over a picture, the fretboard's wood).
    [[nodiscard]] el::color Pick(el::color dark, el::color light) const noexcept
    {
        return IsLight() ? light : dark;
    }

  private:
    using Tokens = guitarfx::uiclient::theme::ThemeTokens;

    [[nodiscard]] const Tokens& T() const noexcept
    {
        return *mInfo->tokens;
    }

    const guitarfx::uiclient::theme::ThemeInfo* mInfo = &guitarfx::uiclient::theme::FindTheme("dark");
    Images* mImages = nullptr;
};

/// Text weights Nano Q draws in, in the theme's face: Regular is the page's own weight (Inter's
/// 400; a step heavier for the themes whose text is set heavier), Medium and SemiBold one and
/// two steps above it. Title is the theme's face and weight for titles (an effect's name, a
/// dialog's), drawn TitleScale() times its size.
enum class Weight
{
    Regular,
    Medium,
    SemiBold,
    Title
};

/// The face for `weight` in the theme last Set: its family (core/nativeui/fonts has its cuts,
/// tools/gen-nano-fonts.mjs makes them) at that weight. UI thread.
[[nodiscard]] el::font_descr Font(Weight weight = Weight::Regular);

/// How much larger than its size a title is drawn (the web UI's font-size-adjust).
[[nodiscard]] float TitleScale();

/// Font(Weight::Title) at `size`, scaled by TitleScale().
[[nodiscard]] el::font_descr TitleFont(float size);

/// A family Nano Q draws for `family` (a face it ships, else Inter) at `weight` (100 to 900):
/// Inter at its three cuts as before, a theme face at the weight asked (the platform picks
/// the nearest cut).
[[nodiscard]] el::font_descr FaceFor(std::string_view family, int weight);

/// A fixed-pitch face, for code (a preset's JSON).
[[nodiscard]] el::font_descr MonoFont();

/// Logical sizes. Everything is laid out in these pixels; the view scale (the zoom) turns them
/// into screen pixels.
namespace metrics
{
inline constexpr float kRadius = 8.0f;
inline constexpr float kGap = 8.0f;
inline constexpr float kPad = 12.0f;
inline constexpr float kBarHeight = 48.0f;
inline constexpr float kRowHeight = 40.0f;
inline constexpr float kTextSize = 14.0f;
inline constexpr float kSmallText = 12.0f;

// The web UI's compact rail layout: a 60 px rail, a 40 px preset bar, a 32 px footer.
inline constexpr float kRailWidth = 60.0f;
inline constexpr float kTopBarHeight = 40.0f;
inline constexpr float kFooterHeight = 32.0f;

// The full layout, above the compact breakpoint (core/ui/ts/compactMode.ts): the PLAY / TONES tab
// row, the control bar with the preset selector in it, and a 44 px footer.
inline constexpr float kTabBarHeight = 36.0f;
inline constexpr float kHeaderHeight = 134.0f;
inline constexpr float kWideFooterHeight = 44.0f;
/// The web UI goes compact at or below either (COMPACT_MAX_WIDTH, COMPACT_MAX_HEIGHT).
inline constexpr float kCompactMaxWidth = 980.0f;
inline constexpr float kCompactMaxHeight = 620.0f;
/// On a touch-first device (TouchFirst) Auto keeps the compact frame up to an iPad Air or Pro 11
/// in landscape: at or below either. The full layout's mouse-sized controls are for larger.
inline constexpr float kTouchCompactMaxWidth = 1200.0f;
inline constexpr float kTouchCompactMaxHeight = 850.0f;
/// From this view height the compact frame shows the chain over the editor, as the full layout
/// does ("split"); below it the two take turns. Taking turns is the last resort: split, the chain
/// turns to icon tiles by itself when its cards would not leave the editor room (IconChain), so a
/// 1024 x 600 tablet less its system bars still splits. The web UI's rule (compactMode.ts) is the
/// same.
inline constexpr float kCompactSplitMinHeight = 520.0f;
/// A compact window as tall as it is wide or taller stacks its bars, as the web UI's does
/// (compactMode.ts's "stack"): a 36 px tab bar over the preset bar in place of the rail. It
/// splits from 600 x 800 (COMPACT_SPLIT_MIN_WIDTH, COMPACT_SPLIT_MIN_HEIGHT).
inline constexpr float kStackTabBarHeight = 36.0f;
/// A compact window this high or lower is short (COMPACT_SHORT_MAX_HEIGHT: a phone held
/// sideways, an 800 x 480 panel): the preset library puts its list first, its folders in a
/// drop-down, and its cards closer. 1024 x 600 is not short.
inline constexpr float kCompactShortMaxHeight = 500.0f;
/// A compact window this wide or narrower, or too low to split, is a phone's (Shell::Phone): one bar
/// over each page.
inline constexpr float kPhoneMaxWidth = 600.0f;
inline constexpr float kStackSplitMinWidth = 600.0f;
inline constexpr float kStackSplitMinHeight = 800.0f;
/// The compact split's stage (chain and editor, between the preset bar and the footer) shorter
/// than this takes the chain as icon tiles whatever its length (signalPath/layout.ts's
/// SIGNAL_PATH_SPLIT_FULL_NODES_MIN_STAGE).
inline constexpr float kSplitCardsMinStage = 480.0f;
/// A folded control bar or chain: the row its chevron and label take.
inline constexpr float kCollapsedBarHeight = 20.0f;
/// The looper strip over the footer, open: compact and full.
inline constexpr float kLooperStripHeight = 46.0f;
inline constexpr float kWideLooperStripHeight = 50.0f;
/// The loop's readout where it has a line of its own over the looper's buttons (an upright phone).
inline constexpr float kLooperReadoutHeight = 38.0f;
/// The margin of a page's content under its section chips at the compact size (Tones, Jam,
/// Settings), at the sides and above; a scrolling page keeps 14 at the right for its scroll bar.
inline constexpr float kPagePad = 12.0f;
inline constexpr float kPagePadTop = 10.0f;
/// The smallest window the compact layout still fits.
inline constexpr float kMinWidth = 640.0f;
inline constexpr float kMinHeight = 400.0f;
/// The same where the screen decides the size, not the player: laid out wider than the screen, a page
/// would run off it.
inline constexpr float kTouchMinWidth = 320.0f;
inline constexpr float kTouchMinHeight = 300.0f;

// Touch sizes (Shell::TouchSizes): every control a finger taps is hit over at least 44 px where
// its bar allows, never under 40, while it is drawn the size it always was, centred in that room.
// The shell sets this before it builds and rebuilds everything when it changes; the controls read
// it as they lay out and draw. One per process, as the setting is the app's.
inline bool gTouchSizes = false;
inline constexpr float kTouchTarget = 44.0f;
inline constexpr float kTouchFloor = 40.0f;

[[nodiscard]] inline bool Touch() noexcept
{
    return gTouchSizes;
}

/// The compact preset bar and footer, and the full layout's control bar, taller for a finger.
[[nodiscard]] inline float TopBarHeight() noexcept
{
    return Touch() ? 48.0f : kTopBarHeight;
}

[[nodiscard]] inline float FooterHeight() noexcept
{
    return Touch() ? 44.0f : kFooterHeight;
}

/// The Controls cells grow by this with touch sizes (Shell::BuildControlCells): their labels and
/// the drop-downs under the knobs take 36 px rows.
inline constexpr float kTouchCellExtra = 40.0f;

[[nodiscard]] inline float HeaderHeight() noexcept
{
    return Touch() ? kHeaderHeight + kTouchCellExtra : kHeaderHeight;
}

/// The room a control drawn `drawn` across takes: at least `target` with touch sizes.
[[nodiscard]] inline float Hit(float drawn, float target = kTouchTarget) noexcept
{
    return Touch() ? std::max(drawn, target) : drawn;
}

/// The size of a label read to work a control, never under 11 px. On a page, badges and units go down to 10.
[[nodiscard]] inline float Readable(float size) noexcept
{
    return std::max(size, 11.0f);
}

/// A face `w` by `h` centred in larger bounds (a control's hit area), never past them.
[[nodiscard]] inline el::rect Face(const el::rect& bounds, float w, float h) noexcept
{
    w = std::min(w, bounds.width());
    h = std::min(h, bounds.height());
    const float left = bounds.left + (bounds.width() - w) * 0.5f;
    const float top = bounds.top + (bounds.height() - h) * 0.5f;
    return el::rect{left, top, left + w, top + h};
}
} // namespace metrics
} // namespace nanoq::ui
