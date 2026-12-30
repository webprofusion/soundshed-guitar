#pragma once

// The layout designer (the web UI's layoutDesigner.ts), over the whole window: the effect's layout
// drawn on a canvas with its elements picked out, moved and resized there, and their properties in
// a panel beside it. What an edit does to the layout's JSON is the shared client's
// (core/src/uiclient/LayoutEditing.h); this is the state the editor's parts share and the canvas.
//
//   LayoutEditor.cpp         opening, closing, the engine's answers, and the draft: drawn and edited
//   LayoutEditorActions.cpp  the clipboard, the element menu, the keys, saving and the files
//   LayoutEditorFrame.cpp    how the window is shared out at each width, the toolbar, the status line
//   LayoutEditorCanvas.cpp   the canvas: the draft drawn, selection, dragging, guides, zoom and pan
//   LayoutEditorLists.cpp    the Add list and the layers list
//   LayoutEditorForm.cpp     the rows properties are made of, and LayoutEditorColours.cpp the picker
//   LayoutEditorPanel.cpp    the layout's, a background's and the standard controls' properties
//   LayoutEditorElementPanel.cpp  a control's, a text's and a rectangle's
//   LayoutEditorMediaPanel.cpp    pictures and shadows, for both

#include "ui/effects/LayoutView.h"
#include "ui/input/Focus.h"
#include "ui/widgets/InlineEdit.h"
#include "ui/widgets/Layout.h"
#include "ui/widgets/Theme.h"
#include "uiclient/EffectLayoutTypes.h"
#include "uiclient/LayoutEditing.h"

#include <elements.hpp>
#include <nlohmann/json.hpp>

#include <chrono>
#include <cstdio>
#include <ctime>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

namespace nanoq::ui
{
namespace layout_edit = guitarfx::uiclient::layout_edit;

/// Now, as the web UI's `new Date().toISOString()` writes it.
[[nodiscard]] inline std::string LayoutNowIso()
{
    const auto now = std::chrono::system_clock::now();
    const auto seconds = std::chrono::system_clock::to_time_t(now);
    const auto millis = std::chrono::duration_cast<std::chrono::milliseconds>(now.time_since_epoch()).count() % 1000;
    std::tm utc{};
#if defined(_WIN32)
    gmtime_s(&utc, &seconds);
#else
    gmtime_r(&seconds, &utc);
#endif
    char text[40];
    std::snprintf(text, sizeof(text), "%04d-%02d-%02dT%02d:%02d:%02d.%03dZ", utc.tm_year + 1900, utc.tm_mon + 1,
                  utc.tm_mday, utc.tm_hour, utc.tm_min, utc.tm_sec, static_cast<int>(millis));
    return text;
}

/// The blend a node plays, whose layouts it draws first ("" for none).
[[nodiscard]] inline std::string LayoutBlendId(const guitarfx::GraphNode& node)
{
    const auto it = node.config.find("blendId");
    return it != node.config.end() ? it->second : std::string();
}

/// The names of the effect's layouts in the library, for a new one's or a copy's to differ from.
[[nodiscard]] std::vector<std::string> LayoutLibraryNames(const guitarfx::uiclient::LayoutLibrary& library,
                                                          const std::string& effectType, const std::string& blendId);

/// One element as the canvas finds it: where it is in the layout's pixels, and how it resizes.
struct LayoutEditorItem
{
    enum class Resize
    {
        None,
        Corner, // a rectangle, the standard controls' area: both ways from the bottom-right corner
        Width,  // a slot row: its width from its right edge
    };

    layout_edit::Ref ref;
    layout_edit::Box box;
    Resize resize = Resize::None;
    /// Drawn by the canvas itself, as the effect cannot draw it: a control for a parameter the
    /// effect no longer has, a slot it does not offer, the standard controls (drawn by the page).
    bool placeholder = false;
    bool powerBadge = false;    // overlay has toggleBypassOnClick
    bool hiddenOverlay = false; // conditional overlay currently hidden in normal play
    std::string caption;
};

/// How the designer shares out the window, by its width in the window's own pixels.
enum class LayoutEditorWidth
{
    Wide,   // the Add list, the canvas, the layers over the properties
    Narrow, // the Add list opens from a button, and the file actions are in a menu
    Small,  // the canvas on top, and the lists and properties as tabs under it
};

[[nodiscard]] inline LayoutEditorWidth LayoutEditorWidthFor(float width)
{
    return width < 720.0f    ? LayoutEditorWidth::Small
           : width < 1100.0f ? LayoutEditorWidth::Narrow
                             : LayoutEditorWidth::Wide;
}

/// A field being typed in: how to keep what was typed, and how to drop it. Nothing: none is.
struct LayoutTyping
{
    std::function<void()> keep;
    std::function<void()> drop;
};

/// A backdrop layout's standard controls as the effect's panel builds them, for it to draw.
struct LayoutStandardControls
{
    Ptr element;
    el::extent size{0.0f, 0.0f};
    float fit = 1.0f; // how far they shrink to fit the box the layout keeps them in
};

/// Asks the effect page's builder (Shell::BuildEffectPage) for those alone: `node`'s, on `layout`.
struct LayoutStandardRequest
{
    const guitarfx::GraphNode& node;
    const guitarfx::uiclient::EffectLayout& layout;
    LayoutStandardControls made;
};

/// The id of the node that stands in for the effect in the designer: no node of any preset has it,
/// so nothing it is drawn with reads or changes the preset.
inline constexpr const char* kLayoutStandInId = "__layout-editor__";

/// What the editor's parts share; owned by the shell while the editor is open.
struct LayoutEditorState
{
    // What is being edited.
    std::string nodeId;
    std::string presetId; // the preset nodeId is in
    std::string effectType;
    std::string blendId;
    std::string effectName;
    bool fromEffect = false;  // opened on an effect of the chain, which then shows what is saved
    nlohmann::json draft;     // the layout as edited
    std::string savedDump;    // the draft as last opened or saved, to tell unsaved changes
    std::string savingDump;   // the draft snapshot sent in the in-flight save, so later edits stay unsaved
    bool inLibrary = false;   // saved before: it can be deleted
    bool fromFactory = false; // a copy of a factory layout, saved as a layout of the user's own

    // Editing.
    layout_edit::EditHistory history;
    layout_edit::Ref selected;
    nlohmann::json clipboard;
    bool pasteInPlace = false; // the clipboard was cut: its first paste goes back where it was
    LayoutTyping typing;       // a field of the properties with something typed and not yet taken
    /// What a background had before its type was changed, by layer and type, to have back.
    std::map<std::pair<int, std::string>, std::string> backgroundsBefore;
    bool preview = false;  // the controls play the effect; nothing is picked out or moved
    bool grid = true;      // the grid drawn, and moves snapped to it
    double zoom = 1.0;     // design pixels to view pixels: 0.25 to 3
    bool fitted = true;    // the whole layout is kept in view as the room for it changes
    double fitLimit = 1.0; // and how big that may draw it: opening, never past its own size

    // How it is laid out.
    enum class Tab
    {
        Properties,
        Layers,
        Add,
    };
    LayoutEditorWidth width = LayoutEditorWidth::Wide;
    Tab tab = Tab::Properties; // the one shown under a small window's canvas
    float panelWidth = 300.0f;
    std::string frameSignature; // what the frame was last built for

    // What the canvas draws (rebuilt from the draft, LayoutEditor.cpp SyncLayoutEditor).
    guitarfx::uiclient::EffectLayout parsed;
    std::vector<LayoutEditorItem> items; // drawing order: bottom first
    guitarfx::GraphNode standIn;         // the effect at its default values, which editing draws
    LayoutStandardControls standard;     // as last built, and for what
    std::string standardFor;
    std::string playsFor; // what the preview last showed of the effect beyond its values

    // Saving, importing, exporting & browsing.
    int saveSerial = -1;         // the lastSave serial before the save sent; -1: none waiting
    bool closeOnceSaved = false; // Save was the answer to closing with changes
    double saveDeadline = 0.0;   // give up waiting for the engine's answer then
    std::string saveError;       // why the last save failed, said until the next
    std::string savedLayoutId;   // the save answered: once it is in the library, show it on the node
    int imageSerial = 0;         // the lastImagePick serial last taken
    int exportSerial = 0;        // the lastExport serial last taken
    int importSerial = 0;        // the lastImport serial last taken
    std::string pendingPickerId;
    std::function<void(const std::string& imageId)> onImagePicked;
    bool lastNodeEnabled = true;
    bool inChain = false; // the effect is in the active chain, for preview to play

    // Where the lists are scrolled to, and the panel-size preview dialog.
    std::weak_ptr<ScrollAnchor> layersScroll;
    std::weak_ptr<ScrollAnchor> panelScroll;
    std::weak_ptr<el::port_base> addScroll;
    bool revealLayer = false; // the row just selected is brought into view
    Ptr nameField;            // the layout's name, in the toolbar: kept as the bars are built again
    std::weak_ptr<el::basic_input_box> nameBox;
    bool sizePreviewOpen = false;
    int sizePreviewPreset = 1; // Laptop (760x520), matching sizePreview.ts

    // What needs building again on the next tick.
    bool canvasDirty = true;
    bool panelDirty = true;  // the Add list and the properties
    bool layersDirty = true; // the layers list
    bool chromeDirty = true; // the toolbar and the status line
    int layoutsRevision = -1;

    [[nodiscard]] bool Unsaved() const
    {
        return draft.dump() != savedDump;
    }

    [[nodiscard]] const LayoutEditorItem* FindItem(const layout_edit::Ref& ref) const
    {
        for (const auto& item : items)
        {
            if (item.ref == ref)
            {
                return &item;
            }
        }

        return nullptr;
    }
};

/// The canvas: the draft drawn at the editor's zoom, centred in the canvas's space or panned
/// across it, with the grid, the elements' outlines, the selection and its handles over it. A
/// press picks the element under it (top first) and a drag moves it, snapped to the grid and to
/// guides along the other elements' edges and centres (Alt places it freely); a press on nothing
/// picks the canvas, and a drag from there or from a background pans. A double press on a text
/// edits it in place. In preview the draft's controls take the events.
class LayoutEditorCanvas final : public el::element, public Focusable
{
  public:
    struct Hooks
    {
        std::function<void(const layout_edit::Ref&)> select;
        /// The draft was changed by a gesture still going on: draw it again.
        std::function<void()> changed;
        /// A gesture that changed the draft has ended; `before` is the layout before it began.
        std::function<void(const nlohmann::json& before)> committed;
        std::function<void(const layout_edit::Ref&, el::point at)> menu;             // a right click, view coordinates
        std::function<void(const layout_edit::Ref&, const std::string& text)> label; // a text edited in place
        std::function<bool(const el::key_info&)> key;
        std::function<void(double zoom, bool fitted)> zoom;
    };

    LayoutEditorCanvas(const Theme& theme, std::weak_ptr<LayoutEditorState> state, Hooks hooks);

    /// The draft drawn at the state's zoom, `size` big (BuildLayoutView's element).
    void SetSubject(Ptr subject, el::extent size);

    /// Puts back what a drag still going on has changed, or drops a text being edited in place.
    /// False when neither is.
    bool CancelGesture();
    /// Takes what has been typed into a text being edited in place.
    void CommitLabel();

    /// The zoom that shows the whole canvas in the space the canvas had when last drawn.
    [[nodiscard]] double FitZoom() const;
    /// The centre of what is in view, in the layout's pixels: where something added goes when
    /// nothing better is free.
    [[nodiscard]] el::point ViewCentre() const;

    el::view_limits limits(const el::basic_context& ctx) const override;
    void draw(const el::context& ctx) override;
    el::element* hit_test(const el::context& ctx, el::point p, bool leaf, bool control) override;
    bool click(const el::context& ctx, el::mouse_button btn) override;
    void drag(const el::context& ctx, el::mouse_button btn) override;
    bool cursor(const el::context& ctx, el::point p, el::cursor_tracking status) override;
    bool scroll(const el::context& ctx, el::point dir, el::point p) override;
    bool key(const el::context& ctx, el::key_info k) override;
    bool text(const el::context& ctx, el::text_info info) override;

    [[nodiscard]] bool Editing() const override
    {
        return mLabelEdit.Active();
    }

    bool wants_control() const override
    {
        return true;
    }

    bool wants_focus() const override
    {
        return true;
    }

    void begin_focus(focus_request) override
    {
        NoteFocus(true);
    }

    bool end_focus() override
    {
        CommitLabel();
        NoteFocus(false);
        return true;
    }

    [[nodiscard]] AccessInfo Describe() const override;

  private:
    enum class Gesture
    {
        None,
        Move,
        Resize,
        Pan,
        Preview, // a press handed to the draft's controls
    };

    struct Guide
    {
        bool vertical = true;
        double at = 0.0; // in the layout's pixels
    };

    enum class HandleKind
    {
        None,
        TopLeft,
        TopRight,
        BottomLeft,
        BottomRight,
        RightEdge,
    };

    [[nodiscard]] el::rect LayoutRect(el::rect bounds) const;
    [[nodiscard]] el::point ToLayout(el::rect bounds, el::point p) const;
    [[nodiscard]] el::rect ToView(el::rect bounds, const layout_edit::Box& box) const;
    [[nodiscard]] const LayoutEditorItem* ItemAt(const LayoutEditorState& state, el::point layoutPoint) const;
    /// The background in front at a point of the layout, or nothing outside it.
    [[nodiscard]] static layout_edit::Ref BackgroundAt(const LayoutEditorState& state, el::point layoutPoint);
    [[nodiscard]] HandleKind HitHandle(const LayoutEditorState& state, el::rect bounds, el::point p) const;

    [[nodiscard]] bool OnHandle(const LayoutEditorState& state, el::rect bounds, el::point p) const
    {
        return HitHandle(state, bounds, p) != HandleKind::None;
    }

    void ClampPan(el::rect bounds);
    void SetZoom(double zoom, el::rect bounds, el::point anchor);
    /// Where a box being moved lines up with the other elements' edges and centres and the
    /// canvas's, within a few screen pixels: its corner each way, and nothing where it meets none.
    /// The guides it met are recorded.
    [[nodiscard]] std::pair<std::optional<double>, std::optional<double>> Snap(const LayoutEditorState& state,
                                                                               const layout_edit::Box& moving);
    void Move(LayoutEditorState& state, double dx, double dy, bool free);
    void Resize(LayoutEditorState& state, double dx, double dy, bool free);
    [[nodiscard]] el::context SubjectContext(const el::context& ctx) const;

    const Theme& mTheme;
    std::weak_ptr<LayoutEditorState> mState;
    Hooks mHooks;
    Ptr mSubject;
    el::extent mSubjectSize{0.0f, 0.0f};
    bool mLaidOut = false;
    el::rect mLastBounds;
    el::point mPan{0.0f, 0.0f}; // how far the canvas is scrolled when bigger than its space

    Gesture mGesture = Gesture::None;
    HandleKind mResizeHandle = HandleKind::BottomRight;
    el::point mPressAt;     // view coordinates
    el::point mStartCorner; // the element's top left (or size, resizing) as the press found it
    layout_edit::Box mStartBox;
    el::point mStartPan;
    nlohmann::json mBefore; // the draft as the gesture found it
    bool mMoved = false;
    std::vector<Guide> mGuides;
    std::optional<el::point> mHover; // in the layout's pixels
    layout_edit::Ref mLabel;         // the text being edited in place
    InlineEdit mLabelEdit;
};
} // namespace nanoq::ui
