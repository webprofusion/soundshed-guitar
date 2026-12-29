#pragma once

/**
 * LayoutEditing.h - Editing a custom effect layout, as the web UI's layout designer does
 * (core/ui/ts/layoutDesigner.ts and layoutDesigner/), for a native UI's editor.
 *
 * The editor works on the layout's own JSON, not on the parsed EffectLayout: a layout made in
 * Soundshed Guitar may carry fields this client does not read (image knobs, switch pictures,
 * its creation time, a newer app's additions), and a save must keep every one of them. A view
 * draws the edited JSON through ParseEffectLayout, as it draws a saved layout.
 *
 * Everything here is a pure function of the JSON and its arguments, so a test can drive it
 * without a UI; the editor itself (Soundshed Nano Q's LayoutEditor*.cpp) holds the selection,
 * the undo history and the gestures.
 */

#include "i18n/Strings.h"
#include "uiclient/ClientState.h"
#include "uiclient/EffectLayoutTypes.h"

#include <nlohmann/json.hpp>

#include <cstddef>
#include <optional>
#include <string>
#include <vector>

namespace guitarfx::uiclient::layout_edit
{
// ── Limits (layoutTypes.ts) ─────────────────────────────────────────────────────────────

inline constexpr int kDefaultGridSize = 8;
inline constexpr double kDefaultWidth = 400.0;
inline constexpr double kDefaultHeight = 280.0;
inline constexpr double kMinWidth = 200.0;
inline constexpr double kMaxWidth = 4096.0;
inline constexpr double kMinHeight = 150.0;
inline constexpr double kMaxHeight = 4096.0;
/// What every layout fitted in before the limits were raised: larger needs a newer app.
inline constexpr double kLegacyMaxWidth = 1024.0;
inline constexpr double kLegacyMaxHeight = 768.0;
inline constexpr int kMaxBackgroundLayers = 2;
/// The smallest a rectangle may be dragged to.
inline constexpr double kMinOverlaySize = 16.0;
/// The narrowest a model or IR selector may be.
inline constexpr double kMinSlotWidth = 120.0;

/// The layout's snap step: its gridSize when that is a whole number from 1 to 64, else 8.
[[nodiscard]] int GridSize(const nlohmann::json& layout);
[[nodiscard]] double Snap(double value, int grid);

/// A new element id, "<prefix>-<milliseconds>-<six base-36 characters>", as the web's.
[[nodiscard]] std::string NewId(const std::string& prefix);

// ── Whole layouts ───────────────────────────────────────────────────────────────────────

/// A first layout for an effect (layoutStore.ts createDefaultLayout): its parameters as knobs, a
/// toggle for each on/off one, four to a row from 40,60 every 80 px, the canvas tall enough.
[[nodiscard]] nlohmann::json NewLayout(const std::string& effectType, const std::string& blendId,
                                       const std::string& name, const std::vector<EffectParamInfo>& params,
                                       const std::string& nowIso);

/// The effect's first layout in place of this one (Reset): the same layout by id, name, author and
/// creation time, with what is on it laid out afresh. Fields this client does not know go with it.
[[nodiscard]] nlohmann::json ResetLayout(const nlohmann::json& layout, const std::vector<EffectParamInfo>& params,
                                         const std::string& nowIso);

/// A copy to build a new layout from (duplicateLayout): its own id, a name that says it is a copy
/// and is none of `takenNames` ("Amp (copy)", then "Amp (copy 2)"), created now, never modified.
[[nodiscard]] nlohmann::json CopyOfLayout(const nlohmann::json& layout, const std::vector<std::string>& takenNames,
                                          const std::string& nowIso);

/// Makes the layout safe to edit: the element lists are arrays, the canvas is within its limits,
/// each background has a layer of its own (normalizeBackgroundLayers), every text label and
/// rectangle has an id.
void Normalize(nlohmann::json& layout);

/// The newer features a layout uses (layoutRequirements.ts), in the web's order.
[[nodiscard]] std::vector<std::string> Requirements(const nlohmann::json& layout);

/// Sets `version` and `requires` from what the layout uses, with the older apps' knob fallbacks,
/// as saving does (stampLayoutRequirements).
void StampRequirements(nlohmann::json& layout);

/// The lowest background layer no background uses, or nullopt when both are taken.
[[nodiscard]] std::optional<int> NextFreeBackgroundLayer(const nlohmann::json& layout);

// ── Elements ────────────────────────────────────────────────────────────────────────────

enum class Kind
{
    None,
    Control,         // id: its paramKey
    Label,           // id: the label's id
    Overlay,         // id: the rectangle's id
    Background,      // layer: its layerIndex
    DefaultControls, // a backdrop layout's standard controls, as one block
};

/// What is selected: one element of the layout, or nothing (the canvas itself).
struct Ref
{
    Kind kind = Kind::None;
    std::string id;
    int layer = -1;

    [[nodiscard]] static Ref Control(std::string key)
    {
        return {Kind::Control, std::move(key), -1};
    }

    [[nodiscard]] static Ref Label(std::string labelId)
    {
        return {Kind::Label, std::move(labelId), -1};
    }

    [[nodiscard]] static Ref Overlay(std::string overlayId)
    {
        return {Kind::Overlay, std::move(overlayId), -1};
    }

    [[nodiscard]] static Ref Background(int layerIndex)
    {
        return {Kind::Background, {}, layerIndex};
    }

    [[nodiscard]] static Ref Controls()
    {
        return {Kind::DefaultControls, {}, -1};
    }

    [[nodiscard]] bool Empty() const
    {
        return kind == Kind::None;
    }

    bool operator==(const Ref& other) const
    {
        return kind == other.kind && id == other.id && layer == other.layer;
    }
};

/// The element's JSON object, or null when the layout has no such element.
[[nodiscard]] nlohmann::json* Find(nlohmann::json& layout, const Ref& ref);
[[nodiscard]] const nlohmann::json* Find(const nlohmann::json& layout, const Ref& ref);

/// Every element, bottom first as the panel stacks them: backgrounds, rectangles, the standard
/// controls (a backdrop) or the controls, then the text.
[[nodiscard]] std::vector<Ref> Elements(const nlohmann::json& layout);

/// The layers list's groups, in its order.
enum class LayerGroup
{
    Labels,
    Controls,
    Rectangles,
    Backgrounds,
};

struct LayerRows
{
    LayerGroup group = LayerGroup::Labels;
    std::vector<Ref> refs;
};

/// Every element as the layers list shows them: grouped, the front-most first in each. A group
/// with nothing in it is left out.
[[nodiscard]] std::vector<LayerRows> LayerGroups(const nlohmann::json& layout);

/// `next`, held so that something `size` long stays between 0 and `room`. One that is already
/// outside, or is longer than the room, is not thrown in: it can come back, and goes no further
/// out than `from` (geometry.ts keepInside).
[[nodiscard]] double KeepInside(double next, double size, double room, double from);

/// Where the element's top-left corner is; nullopt for a background or a missing element.
[[nodiscard]] std::optional<LayoutPoint> PositionOf(const nlohmann::json& layout, const Ref& ref);
/// Moves it there (rounded), keeping it on the canvas by the size it is `drawn` at; without one, a
/// rectangle by its own size and anything else by a little of it. False when it cannot move.
bool SetPosition(nlohmann::json& layout, const Ref& ref, double x, double y,
                 std::optional<LayoutSize> drawn = std::nullopt);
/// A rectangle's size, a slot control's width, the standard controls' area; nullopt for others.
[[nodiscard]] std::optional<LayoutSize> SizeOf(const nlohmann::json& layout, const Ref& ref);
/// Sets one of those (rounded, a rectangle no smaller than kMinOverlaySize, a slot no narrower
/// than kMinSlotWidth). False otherwise.
bool SetSize(nlohmann::json& layout, const Ref& ref, double width, double height);
/// A slot control as wide as the name it shows; the standard controls with no area to stay in.
void ClearSize(nlohmann::json& layout, const Ref& ref);
/// One side of the area the standard controls stay in; the other, when there is no area yet, is
/// the room left on the canvas. No value takes the area away.
void SetControlsAreaSide(nlohmann::json& layout, bool isWidth, std::optional<double> value);
/// That area out to the canvas's right and bottom edges, with the margins it has on the left and top.
void FitControlsArea(nlohmann::json& layout);

bool Remove(nlohmann::json& layout, const Ref& ref);

/// The new label's or rectangle's ref; `at` is its top-left corner.
Ref AddLabel(nlohmann::json& layout, LayoutPoint at, const std::string& text = Tr("layouts.newLabel"));
Ref AddOverlay(nlohmann::json& layout, LayoutPoint at);
/// A round red rectangle that switches the effect on and off, kFootswitchSize across.
inline constexpr double kFootswitchSize = 64.0;
Ref AddFootswitch(nlohmann::json& layout, LayoutPoint at);
/// A colour layer on the next free layer; an empty ref when both are taken.
Ref AddColourBackground(nlohmann::json& layout, const std::string& colour = "#1a1a2e");
/// The picture on `layer`, over what was there: how it is sized, moved and faded stays, and a new
/// layer starts contained and opaque.
Ref SetImageBackground(nlohmann::json& layout, int layer, const std::string& imageId);

/// A resource slot the layout can place (buildResourceCandidates): an exposed slot, else the
/// effect's own model or IR.
struct ResourceCandidate
{
    std::string controlKey; // "__resource__:<id>:<index>"
    std::string displayName;
    std::string resourceType;
    int resourceIndex = 0;
    std::string exposedResourceId;
    bool allowBrowseFile = true;
};

[[nodiscard]] std::vector<ResourceCandidate> ResourceCandidates(const EffectTypeInfo* type,
                                                                const std::vector<ExposedResourceInfo>& exposed);

/// The control keys the layout places.
[[nodiscard]] std::vector<std::string> UsedControlKeys(const nlohmann::json& layout);

/// A knob for the parameter (a toggle for an on/off one) at `at`, or an empty ref when the layout
/// already has one.
Ref AddParamControl(nlohmann::json& layout, const EffectParamInfo& param, LayoutPoint at);
Ref AddResourceControl(nlohmann::json& layout, const ResourceCandidate& slot, LayoutPoint at);

/// What Copy keeps of an element: {"kind": ..., "element": {...}}; null for nothing copyable
/// (a background, the standard controls).
[[nodiscard]] nlohmann::json CopyElement(const nlohmann::json& layout, const Ref& ref);
/// The copy added `dx`, `dy` from where it was, with an id of its own. A control comes back only
/// when the layout has none for its parameter yet; otherwise an empty ref.
Ref Paste(nlohmann::json& layout, const nlohmann::json& clipboard, double dx, double dy);

/// Moves the element up (+1, drawn later) or down (-1) among its own kind; two backgrounds swap
/// layers. False when it is already at that end.
bool Restack(nlohmann::json& layout, const Ref& ref, int delta);
[[nodiscard]] bool CanRestack(const nlohmann::json& layout, const Ref& ref, int delta);

/// A rectangle on the canvas, in design pixels from its top-left corner.
struct Box
{
    double x = 0.0, y = 0.0, width = 0.0, height = 0.0;

    [[nodiscard]] bool Overlaps(const Box& other) const
    {
        return x < other.x + other.width && other.x < x + width && y < other.y + other.height && other.y < y + height;
    }
};

/// Where something `width` x `height` fits on the canvas without covering `taken`: the first
/// grid position scanning rows from the top left (after a margin, which is given up only when
/// nothing fits inside it), else the canvas centre, a little further on for each one already there.
[[nodiscard]] LayoutPoint FreeSpot(const nlohmann::json& layout, double width, double height,
                                   const std::vector<Box>& taken);

/// What the element is, for the layers list: "Knob", "Text"... and its name: "Gain", "New Label".
struct ElementName
{
    std::string kind;
    std::string name;
};

[[nodiscard]] ElementName NameOf(const nlohmann::json& layout, const Ref& ref, const EffectTypeInfo* type);

/// Whether the element is a control for a parameter or a model or IR slot the effect does not have;
/// the effect panel leaves it out.
[[nodiscard]] bool IsMissingControl(const nlohmann::json& layout, const Ref& ref, const EffectTypeInfo* type,
                                    const std::vector<ResourceCandidate>& slots);

// ── Colours ─────────────────────────────────────────────────────────────────────────────

/// `text` as "#rrggbb": three or six hex digits, with or without the "#". Nullopt for anything else.
[[nodiscard]] std::optional<std::string> ParseHexColour(const std::string& text);

/// A colour as the picker's sliders show it: hue 0 to 360, saturation and lightness 0 to 1.
struct Hsl
{
    double hue = 0.0, saturation = 0.0, lightness = 0.0;
};

[[nodiscard]] Hsl HexToHsl(const std::string& hex);
[[nodiscard]] std::string HslToHex(const Hsl& colour);

// ── Align, shadows, image controls, assets & import ────────────────────────────────────

enum class AlignEdge
{
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
};

/// Aligns a control, label, rectangle or the standard controls to the canvas using its rendered
/// size (alignTools.ts).
bool AlignElement(nlohmann::json& layout, const Ref& ref, LayoutSize elementSize, AlignEdge edge);

/// Default light for layout.controlShadow (layoutShadows.ts).
[[nodiscard]] nlohmann::json ControlShadowDefaults();
void SetControlShadowEnabled(nlohmann::json& layout, bool enabled);
void SetControlShadowField(nlohmann::json& layout, const std::string& field, double value);
void SetControlCastShadow(nlohmann::json& layout, const std::string& paramKey, bool cast);

struct StripGrid
{
    int frames = 0;
    int columns = 1;
};

/// Frames and columns of a square-frame filmstrip (layoutKnobImages.ts squareFrameStrip).
[[nodiscard]] std::optional<StripGrid> SquareFrameStrip(int width, int height);
/// A LayoutImageStrip JSON for `imageId` holding `frames` frames (layoutKnobImages.ts stripFor).
[[nodiscard]] nlohmann::json StripFor(const std::string& imageId, int width, int height, int frames);

/// Edits `owner["knobImage"]` where `owner` is either the layout JSON or a control's style JSON.
void SetKnobImageMode(nlohmann::json& owner, const std::string& mode,
                      const std::map<std::string, LayoutImageRef>& images);
void SetKnobImageId(nlohmann::json& owner, const std::string& imageId,
                    const std::map<std::string, LayoutImageRef>& images);

/// Edits `owner[key]` ("switchImage" on layout, or "toggleImage" on control style):
/// field is "offImageId", "onImageId", or "strip". Empty `imageId` clears that field.
void SetSwitchImageField(nlohmann::json& owner, const char* key, const std::string& field, const std::string& imageId,
                         const std::map<std::string, LayoutImageRef>& images, int defaultFrames = 2);
void SetSwitchStripFrames(nlohmann::json& owner, const char* key, int frames,
                          const std::map<std::string, LayoutImageRef>& images);

/// Edits `style["sliderImage"]`: field is "trackImageId", "thumbImageId", or "strip".
void SetSliderImageField(nlohmann::json& style, const std::string& field, const std::string& imageId,
                         const std::map<std::string, LayoutImageRef>& images, int defaultFrames = 64);
void SetSliderStripFrames(nlohmann::json& style, int frames, const std::map<std::string, LayoutImageRef>& images);

[[nodiscard]] bool IsValidImageLicense(const std::string& id);
/// Single-line, collapsed spaces, trimmed, <= 300 UTF-8 bytes (layoutImageCredits.ts cleanCredit).
[[nodiscard]] std::string CleanCredit(const std::string& text);

/// Category of `image`: its stored category when set, else inferred from usage across `rawLayouts`
/// (background -> knob -> switch -> general), matching layoutImageCategories.ts.
[[nodiscard]] std::string InferImageCategory(const LayoutImageRef& image,
                                             const std::map<std::string, nlohmann::json>& rawLayouts);

struct LayoutAssetEntry
{
    std::string imageId;
    std::vector<std::string> uses;
    std::vector<std::string> warnings;
    std::uint64_t decodedBytes = 0;
};

/// Ordered unique images referenced by `layout`, with where each is used and any hi-res warnings.
[[nodiscard]] std::vector<LayoutAssetEntry> CollectLayoutAssets(const nlohmann::json& layout,
                                                                const std::map<std::string, LayoutImageRef>& images);

/// Replaces every reference to `fromId` with `toId` across the layout; returns replacement count.
int ReplaceImageId(nlohmann::json& layout, const std::string& fromId, const std::string& toId);

[[nodiscard]] std::string FormatByteSize(std::uint64_t bytes);

struct PreparedImport
{
    nlohmann::json layout;
    int unmatchedControls = 0;
};

/// Normalizes and retargets an imported layout to the open designer slot (layoutImport.ts).
[[nodiscard]] PreparedImport PrepareImportedLayout(const nlohmann::json& rawImported, const std::string& openEffectType,
                                                   const std::string& openBlendId, const std::string& openLayoutId,
                                                   const std::string& fallbackName,
                                                   const std::vector<std::string>& validParamKeys,
                                                   const std::vector<std::string>& validResourceKeys,
                                                   const std::string& nowIso);

// ── Undo ────────────────────────────────────────────────────────────────────────────────

/// The editor's undo and redo stacks: whole layouts, at most kMaxSteps of them. A step recorded
/// with the same key as the last within a second joins it, so typing a name or dragging a
/// slider field is one step, not one per character.
class EditHistory
{
  public:
    static constexpr std::size_t kMaxSteps = 50;

    /// `before` is the layout as it was before the edit; `now` is in seconds.
    void Record(const nlohmann::json& before, const std::string& key, double now);
    /// Steps `current` back (or on); false when there is nothing to step to.
    bool Undo(nlohmann::json& current);
    bool Redo(nlohmann::json& current);
    void Clear();

    /// The next edit starts a step of its own, whatever its key.
    void Break()
    {
        mLastKey.clear();
    }

    /// From now to Release, edits with this key are one step however long they take: a drag, or a
    /// colour picker that is open.
    void Hold(const std::string& key)
    {
        mHeldKey = key;
        mLastKey.clear();
    }

    void Release()
    {
        mHeldKey.clear();
        mLastKey.clear();
    }

    [[nodiscard]] std::size_t UndoCount() const
    {
        return mUndo.size();
    }

    [[nodiscard]] std::size_t RedoCount() const
    {
        return mRedo.size();
    }

  private:
    std::vector<std::string> mUndo, mRedo;
    std::string mLastKey, mHeldKey;
    double mLastTime = -1.0e9;
};
} // namespace guitarfx::uiclient::layout_edit
