#pragma once

/**
 * EffectLayouts.h - Which custom layout an effect is drawn with, and the arithmetic of drawing
 * one: its scale, its colours, its controls' sizes and its image knobs.
 *
 * Each function follows the web UI's own (named alongside), so a layout looks and resolves the
 * same in Soundshed Guitar and Soundshed Nano Q: layoutPreferences.ts decides between the
 * standard controls and a layout, layoutScaling.ts sizes it, layoutRenderer.ts and
 * layoutControlImages.ts draw it, layoutKnobImages.ts turns its image knobs.
 */

#include "config/AppConfig.generated.h"
#include "uiclient/ClientState.h"
#include "uiclient/EffectLayoutTypes.h"

#include <nlohmann/json.hpp>

#include <cstdint>
#include <functional>
#include <optional>
#include <string>
#include <vector>

namespace guitarfx::uiclient
{
// ── Reading ─────────────────────────────────────────────────────────────────────────────

/// A layout as the library or a layout.json holds it; every field optional, and a field of the
/// wrong type reads as its default, since layouts are imported from files.
[[nodiscard]] EffectLayout ParseEffectLayout(const nlohmann::json& layout);
[[nodiscard]] LayoutLibrary ParseLayoutLibrary(const nlohmann::json& library);
[[nodiscard]] LayoutImageRef ParseLayoutImageRef(const nlohmann::json& image);

/// Which copy of `image` to draw where it covers `drawnWidth` pixels across at `pixelRatio` device
/// pixels per pixel: the edge of the smallest copy at least that wide, or 0 for the original when
/// none is (layoutRenditions.ts chooseRenditionUrl).
[[nodiscard]] int ChooseLayoutRendition(const LayoutImageRef& image, double drawnWidth, double pixelRatio);

/// Every image id `layout` draws on, each once, in the order they appear (layoutImageIds).
[[nodiscard]] std::vector<std::string> LayoutImageIds(const EffectLayout& layout);

// ── Fonts (layoutRenderer.ts) ───────────────────────────────────────────────────────────

/// A font or colour value from a layout, trimmed, or empty when it could do more than set its one
/// property (safeCssValue): layouts are imported from files.
[[nodiscard]] std::string SafeLayoutCssValue(const std::string& value);

/// A CSS font-weight as a number from 100 to 900: normal 400, bold 700; anything unreadable 400.
[[nodiscard]] int LayoutFontWeight(const std::string& value);

/// The families in a CSS font-family list, in order, their quotes and spaces stripped.
[[nodiscard]] std::vector<std::string> LayoutFontFamilies(const std::string& cssFamilies);

/// What ResolveLayoutFontFamily answers for a monospace family: the platform's fixed-pitch face.
inline constexpr const char* kLayoutMonospaceFamily = "monospace";

/// The family a native UI draws a layout's CSS family list with: the first it can, taking a face
/// the app ships (Inter, Oswald, Archivo, Fraunces) by name, serif as Fraunces, sans-serif as
/// Inter, monospace as kLayoutMonospaceFamily, and another family only when `installed` finds it;
/// Inter when none of them can be drawn. Empty for no list (or inherit): the theme's own face.
[[nodiscard]] std::string ResolveLayoutFontFamily(const std::string& cssFamilies,
                                                  const std::function<bool(const std::string&)>& installed);

// ── Choosing a layout (layoutPreferences.ts) ────────────────────────────────────────────

/// The app setting holding the rules, and the layout id that stands for the standard controls.
inline constexpr const char* kLayoutPreferencesSetting = settings::kUiEffectLayoutPreferences;
inline constexpr const char* kStandardLayoutId = "__standard__";

struct LayoutPreferenceRule
{
    std::string id;
    std::string lookupKey;
    std::string scope; // "effectType", "keyword" or "preset"
    std::string layoutId;
    std::string keyword; // lower case
    std::string presetId;
    std::string presetName;
    std::string createdAt;
};

/// The rules in the app settings, malformed entries left out.
[[nodiscard]] std::vector<LayoutPreferenceRule> ParseLayoutPreferenceRules(const nlohmann::json& appSettings);

/// A node's lookup keys, most specific first: "<type>::<blendId>" for a blend, then the type.
[[nodiscard]] std::vector<std::string> LayoutLookupKeys(const std::string& effectType, const std::string& blendId);

struct LayoutResolutionContext
{
    std::string effectType;
    std::string blendId;
    std::string matchText; // the node's names, for keyword rules (LayoutMatchText)
    std::string presetId;
};

struct LayoutSelection
{
    std::optional<std::string> layoutId; // empty when nothing is configured
    std::string source;                  // "preset", "keyword", "effectType", "libraryDefault", "none"
    std::optional<LayoutPreferenceRule> rule;
};

/// Preset rule, then keyword rule (longest keyword wins), then effect-type rule, for each
/// lookup key in turn; with no rule at all, the library's default when it exists.
[[nodiscard]] LayoutSelection ResolveLayoutSelection(const LayoutLibrary* library,
                                                     const std::vector<LayoutPreferenceRule>& rules,
                                                     const LayoutResolutionContext& context);

/// The layouts a node can pick, de-duplicated across its lookup keys.
[[nodiscard]] std::vector<const LayoutLibraryEntry*> AvailableLayoutEntries(const LayoutLibrary& library,
                                                                            const std::string& effectType,
                                                                            const std::string& blendId);

/// The layout the effect header's "Custom layout" stands for: the first rule that fits the node and
/// names a layout it has, else the library's default, else the first layout there is; null when it
/// has none. While a custom layout shows, that one (customLayoutEntryFor).
[[nodiscard]] const LayoutLibraryEntry* CustomLayoutEntryFor(const LayoutLibrary& library,
                                                             const std::vector<LayoutPreferenceRule>& rules,
                                                             const LayoutResolutionContext& context);

/// The library's default layout for an effect (or one blend of it, falling back to the effect's),
/// or null: what the FX Library's card pictures (layoutRenderer.ts getCustomLayout).
[[nodiscard]] const EffectLayout* DefaultLibraryLayout(const LayoutLibrary& library, const std::string& effectType,
                                                       const std::string& blendId = {});

/// The picture in an image data URL (png, jpeg, gif or webp, base64), or empty for anything
/// else (utils.ts safeImageDataUrl).
[[nodiscard]] std::string ImageDataUrlBytes(const std::string& dataUrl);

[[nodiscard]] const EffectLayout* FindLayoutById(const LayoutLibrary& library, const std::string& layoutId,
                                                 const std::string& effectType, const std::string& blendId);

/// The lower-cased text keyword rules match: the node's automatic name, its own title, its
/// models' or IRs' names and its effect's name (nodeLabels.ts buildNodeLayoutMatchText).
[[nodiscard]] std::string LayoutMatchText(const ClientState& state, const GraphNode& node);

/// The context a node is resolved in: its type, blend, names and the active preset.
[[nodiscard]] LayoutResolutionContext LayoutContextForNode(const ClientState& state, const GraphNode& node);

/// The layout a node is drawn with, or null for the standard controls.
[[nodiscard]] const EffectLayout* ResolveLayoutForNode(const ClientState& state, const GraphNode& node);

/// The rules after choosing `layoutId` (or kStandardLayoutId) for the node, as the app setting
/// holds them. It is recorded at the scope that decided what shows now (the same preset or
/// keyword, else the effect type), since a broader rule would lose to that one. A rule for the same key, scope and
/// keyword or preset is replaced (setLayoutPreference).
[[nodiscard]] nlohmann::json RulesWithLayoutChoice(const nlohmann::json& appSettings, const ClientState& state,
                                                   const GraphNode& node, const std::string& layoutId,
                                                   const std::string& nowIso);

/// The rules after adding `rule` (its id and time made here), replacing one for the same key,
/// scope and keyword or preset: the web's setLayoutPreference. A keyword is trimmed and lower
/// cased; a keyword or preset belongs only to its own scope.
[[nodiscard]] nlohmann::json RulesWithLayoutPreference(const nlohmann::json& appSettings, LayoutPreferenceRule rule,
                                                       const std::string& nowIso);

/// The rules without the one with `ruleId` (removeLayoutPreference).
[[nodiscard]] nlohmann::json RulesWithoutLayoutPreference(const nlohmann::json& appSettings, const std::string& ruleId);
/// The rules without any that choose `layoutId`: what is left once that layout is deleted.
[[nodiscard]] nlohmann::json RulesWithoutLayout(const nlohmann::json& appSettings, const std::string& layoutId);

/// The rules for a node's lookup keys, in the order they were made (getLayoutPreferenceRulesForKeys).
[[nodiscard]] std::vector<LayoutPreferenceRule> LayoutRulesForKeys(const nlohmann::json& appSettings,
                                                                   const std::vector<std::string>& lookupKeys);

/// Make or model words from a node's names to match a keyword rule on: three letters or more,
/// not a plain number or a common word ("amp", "cab", "clean"...), at most `limit` of them
/// (suggestLayoutKeywords).
[[nodiscard]] std::vector<std::string> SuggestLayoutKeywords(const std::string& matchText, std::size_t limit = 6);

/// A rule's scope as the picker's Rules tab names it: "This effect type", "Preset: <name>",
/// "Matching \"<keyword>\"".
[[nodiscard]] std::string LayoutRuleScopeLabel(const LayoutPreferenceRule& rule);

/// Where the node's layout comes from, as the picker's note says it ("Currently set by a preset
/// rule." ...).
[[nodiscard]] std::string LayoutSourceNote(const LayoutSelection& selection);

// ── Sizing (layoutScaling.ts) ───────────────────────────────────────────────────────────

struct LayoutScaleResult
{
    double scale = 1.0;
    bool centred = false;   // narrower than the space, and placed in its middle
    bool overflows = false; // wider than the space at this scale
};

/// The uniform scale for a layout. Without a scaling block it is drawn at its own size when it
/// fits and shrunk to the width when it does not; it never grows. `availableHeight` <= 0 is
/// unbounded.
[[nodiscard]] LayoutScaleResult ComputeLayoutScale(double designWidth, double designHeight, double availableWidth,
                                                   double availableHeight, const std::optional<LayoutScaling>& scaling);

// ── Colours (layoutRenderer.ts safeCssValue, colorWithAlpha) ────────────────────────────

struct LayoutColour
{
    std::uint8_t r = 0, g = 0, b = 0;
    double a = 1.0;
};

/// A CSS colour a layout may hold: #rgb, #rgba, #rrggbb, #rrggbbaa, rgb()/rgba(), a basic named
/// colour or "transparent"; nullopt for anything else.
[[nodiscard]] std::optional<LayoutColour> ParseLayoutColour(const std::string& css);

struct LayoutGradientStop
{
    LayoutColour colour;
    double offset = 0.0; // 0..1 along the gradient line
};

/// What a colour or gradient background paints. A gradient other than a linear one, or a value
/// that does not parse, paints nothing.
struct LayoutPaint
{
    enum class Kind
    {
        None,
        Solid,
        Linear
    };

    Kind kind = Kind::None;
    LayoutColour colour;
    double angleDegrees = 180.0; // CSS: 0 points up, 90 right, 180 down
    std::vector<LayoutGradientStop> stops;
};

[[nodiscard]] LayoutPaint ParseLayoutPaint(const std::string& css);

/// The ends of a CSS linear gradient's line across a w x h box from its centre, as offsets.
void LinearGradientLine(double angleDegrees, double width, double height, double& x0, double& y0, double& x1,
                        double& y1);

// ── Controls (layoutRenderer.ts, layoutControlImages.ts) ────────────────────────────────

enum class LayoutControlKind
{
    Knob,
    Toggle,
    Slider,
    Resource
};

[[nodiscard]] bool IsLayoutResourceControl(const LayoutControl& control);
[[nodiscard]] LayoutControlKind ClassifyLayoutControl(const LayoutControl& control, const EffectParamInfo* param);

/// A slot control's resource type and index: from its fields, else from a
/// "__resource__:<type>:<index>" key; nullopt when it names neither.
struct LayoutResourceSlot
{
    std::string resourceType;
    int resourceIndex = 0;
};

[[nodiscard]] std::optional<LayoutResourceSlot> LayoutControlResourceSlot(const LayoutControl& control);

/// The label: its override, else the parameter's name, else its key.
[[nodiscard]] std::string LayoutControlLabel(const LayoutControl& control, const EffectParamInfo* param);

/// Text sizes: the control's own, else the layout's, else 10 (label) or 9 (value), in 6..96.
[[nodiscard]] double LayoutLabelFontSize(const EffectLayout& layout, const LayoutControl& control);
[[nodiscard]] double LayoutValueFontSize(const EffectLayout& layout, const LayoutControl& control);
/// Colours: the control's own, else the layout's; nullopt for the theme's.
[[nodiscard]] std::optional<LayoutColour> LayoutLabelColour(const EffectLayout& layout, const LayoutControl& control);
[[nodiscard]] std::optional<LayoutColour> LayoutValueColour(const EffectLayout& layout, const LayoutControl& control);
/// How wide a label may be before it ends in an ellipsis: the layout's cap, else 80.
[[nodiscard]] double LayoutLabelMaxWidth(const EffectLayout& layout);

inline constexpr double kLayoutDefaultKnobDiameter = 38.0;

/// A size from a layout clamped to [lo, hi] and rounded, or nullopt when it is not a number.
[[nodiscard]] std::optional<double> LayoutSizeValue(const std::optional<double>& value, double lo, double hi);
[[nodiscard]] double LayoutKnobDiameter(const LayoutControlStyle& style); // 16..512, default 38
[[nodiscard]] double LayoutSliderLength(const LayoutControlStyle& style); // 24..2048, default 80
/// A switch's size: its own (8..512 each), else 36 wide and, from a strip or its pictures'
/// shape, as high as that makes it, else 20 (imageToggleSize).
[[nodiscard]] LayoutSize LayoutToggleSize(const LayoutControlStyle& style);

/// Whether the style draws its toggle from pictures: a strip, or both an off and an on.
[[nodiscard]] bool UsableToggleImage(const LayoutControlStyle& style);

/// A filmstrip slider's size along and across its travel, which runs up a tall frame and across
/// a wide one (stripSliderSize).
struct LayoutStripSliderSize
{
    double width = 80.0;
    double height = 20.0;
    bool vertical = false;
};

[[nodiscard]] LayoutStripSliderSize StripSliderSize(const LayoutControlStyle& style, const LayoutImageStrip& strip);

/// Gives each control the layout's knob picture and switch where it has none of its own and
/// takes the layout's (withLayoutKnobImage, withLayoutSwitchImage). ParseEffectLayout does this.
void ApplyLayoutControlImages(EffectLayout& layout);

/// A knob's or toggle's shadow under the layout's light (controlShadowSvg): the footprint swept
/// away from the light, as a hull in the control's own coordinates (its box from 0,0), drawn with
/// round joins `radius` wide, blurred by `blur`, darkest at the control.
struct ControlShadowShape
{
    std::vector<LayoutPoint> hull;
    double radius = 0.0;
    double blur = 0.0;
    double opacity = 0.5;
    LayoutPoint fadeFrom; // where the shadow is darkest...
    LayoutPoint fadeTo;   // ...and where it has faded to 0.3 of that
};

[[nodiscard]] ControlShadowShape ControlShadowOf(const LayoutControlShadow& light, double width, double height,
                                                 double radius);

/// The control's image knob when it is usable (a face, and a frame count for a filmstrip).
[[nodiscard]] const LayoutKnobImage* UsableKnobImage(const LayoutControlStyle& style);

/// A filmstrip's frame count when `frames` is a whole number from 2 to 1024, else 0.
[[nodiscard]] int FilmstripFrameCount(double frames);
/// The frame (0-based) for a knob position of 0..1.
[[nodiscard]] int FilmstripFrame(double position, int frames);

struct FilmstripCell
{
    int column = 0;
    int row = 0;
    int columns = 1;
    int rows = 1;
};

/// Where `frame` sits in a strip or sheet of `columns` columns.
[[nodiscard]] FilmstripCell FilmstripCellOf(int frame, int frames, int columns);

/// A turning face's angle in degrees for a knob position of 0..1.
[[nodiscard]] double KnobFaceAngle(double position, double minAngle = -135.0, double maxAngle = 135.0);

/// Whether an overlay is drawn for a node bypassed or not (its bypass hotspot is always there).
[[nodiscard]] bool LayoutOverlayVisible(const LayoutOverlay& overlay, bool bypassed);
} // namespace guitarfx::uiclient
