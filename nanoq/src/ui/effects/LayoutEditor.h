#pragma once

// The layout designer (the web UI's layoutDesigner.ts), over the whole window: the effect's layout
// drawn on a canvas with its elements picked out, moved and resized there, and their properties in
// a panel beside it. What an edit does to the layout's JSON is the shared client's
// (core/src/uiclient/LayoutEditing.h); this is the state the editor's parts share and the canvas.
//
//   LayoutEditor.cpp       opening, closing, saving, the toolbar and the keys (Shell methods)
//   LayoutEditorCanvas.cpp the canvas: the draft drawn, selection, dragging, guides, zoom and pan
//   LayoutEditorPanel.cpp  adding elements, the layers list, and the selection's properties

#include "ui/effects/LayoutView.h"
#include "ui/input/Focus.h"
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
#include <memory>
#include <set>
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

/// A node standing in for one the preset no longer has, so the draft can still be drawn.
[[nodiscard]] const guitarfx::GraphNode& LayoutStandIn(const std::string& effectType);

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

/// What the editor's parts share; owned by the shell while the editor is open.
struct LayoutEditorState
{
    // What is being edited.
    std::string nodeId;
    std::string effectType;
    std::string blendId;
    std::string effectName;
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
    bool preview = false;      // the controls play the effect; nothing is picked out or moved
    bool grid = true;          // the grid drawn, and moves snapped to it
    double zoom = 1.0;         // design pixels to view pixels: 0.25 to 3
    bool fitPending = true;    // zoom to fit once the canvas's size is known
    float panelWidth = 300.0f;

    // What the canvas draws (rebuilt from the draft, LayoutEditor.cpp SyncLayoutEditor).
    guitarfx::uiclient::EffectLayout parsed;
    std::vector<LayoutEditorItem> items; // drawing order: bottom first

    // Saving, importing, exporting & browsing.
    int saveSerial = -1;         // the lastSave serial before the save sent; -1: none waiting
    bool closeOnceSaved = false; // Save was the answer to closing with changes
    double saveDeadline = 0.0;   // give up waiting for the engine's answer then
    std::string savedLayoutId;   // the save answered: once it is in the library, show it on the node
    int imageSerial = 0;         // the lastImagePick serial last taken
    int exportSerial = 0;        // the lastExport serial last taken
    int importSerial = 0;        // the lastImport serial last taken
    std::string pendingPickerId;
    std::function<void(const std::string& imageId)> onImagePicked;
    bool lastNodeEnabled = true;

    // Collapsible sidebar sections, kept scroll positions, and panel-size preview dialog.
    std::set<std::string> collapsedGroups;
    std::weak_ptr<el::port_base> layersScroll;
    std::weak_ptr<el::port_base> panelScroll;
    bool sizePreviewOpen = false;
    int sizePreviewPreset = 1; // Laptop (760x520), matching sizePreview.ts

    // What needs building again on the next tick.
    bool canvasDirty = true;
    bool panelDirty = true;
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
/// picks the canvas, and a drag from there pans. In preview the draft's controls take the events.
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
        std::function<void(const layout_edit::Ref&, el::point at)> menu; // a right click, view coordinates
        std::function<bool(const el::key_info&)> key;
        std::function<void(double zoom, bool fitted)> zoom;
    };

    LayoutEditorCanvas(const Theme& theme, std::weak_ptr<LayoutEditorState> state, Hooks hooks);

    /// The draft drawn at the state's zoom, `size` big (BuildLayoutView's element).
    void SetSubject(Ptr subject, el::extent size);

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
    [[nodiscard]] HandleKind HitHandle(const LayoutEditorState& state, el::rect bounds, el::point p) const;

    [[nodiscard]] bool OnHandle(const LayoutEditorState& state, el::rect bounds, el::point p) const
    {
        return HitHandle(state, bounds, p) != HandleKind::None;
    }

    void ClampPan(el::rect bounds);
    void SetZoom(double zoom, el::rect bounds, el::point anchor);
    /// Snaps a box being moved to the other elements' edges and centres and the canvas's, within
    /// a few screen pixels, recording the guides it met; returns the snapped corner.
    [[nodiscard]] el::point Snap(const LayoutEditorState& state, layout_edit::Box moving);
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
};
} // namespace nanoq::ui
