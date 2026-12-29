//! What the layout designer keeps while it is open.

use super::*;
use serde_json::Value;
use std::collections::HashMap;

/// What the layout designer has picked to edit: the layout itself, the effect's standard controls
/// on its backdrop, or an element by its place in its list in the layout's JSON.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LayoutPick {
    #[default]
    Layout,
    StandardControls,
    Control(usize),
    Label(usize),
    Overlay(usize),
    Background(usize),
}

/// Takes what was typed or picked.
pub type LayoutTextCommit = std::rc::Rc<dyn Fn(&mut AppState, &str)>;

/// A property field while it is typed in; the layout changes when it is committed.
pub struct LayoutField {
    pub edit: TextEdit,
    pub was: String,
    pub commit: LayoutTextCommit,
}

/// A picture being chosen from the image library.
#[derive(Clone)]
pub struct LayoutImagePick {
    pub current: String,
    pub apply: LayoutTextCommit,
    /// The picture the arrow keys are on.
    pub focused: String,
}

/// An element cut or copied.
#[derive(Clone, Debug)]
pub struct LayoutClip {
    /// The list of the layout it is from.
    pub list: &'static str,
    pub element: Value,
    /// The size it was drawn at.
    pub size: [f64; 2],
    /// Pasted where it was, as after a cut; otherwise a little way from it.
    pub in_place: bool,
    pub effect_type: String,
}

/// The panel of the smallest window that shows below the surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayoutTab {
    #[default]
    Properties,
    Layers,
    Add,
}

pub struct LayoutDesignerState {
    pub open: bool,
    /// The layout as a save would write it. Every edit changes this and nothing else, so what the
    /// designer does not know stays as it came.
    pub doc: Value,
    /// `doc` as it was opened or last saved, to tell whether anything changed.
    pub saved_doc: Value,
    /// What the layout is called when its name is left empty: its effect, and its blend.
    pub fallback_name: String,
    pub preview: bool,
    /// The panel size shown by "Preview at panel size".
    pub size_preview: Option<usize>,
    pub zoom: f32,
    /// How far the layout is moved under the surface's top left corner, in window points.
    pub pan: [f32; 2],
    /// The surface in the window, as it was last laid out.
    pub room: [f32; 4],
    /// Shown whole: it is fitted again when the surface changes size.
    pub fitted: bool,
    /// `pan` as a drag of the surface found it.
    pub pan_from: Option<[f32; 2]>,
    pub show_grid: bool,
    pub selected: LayoutPick,
    /// The layers list has yet to show the row of what is selected.
    pub reveal: bool,
    /// Drawn sizes in the layout's pixels; and the canvas's width as measured.
    pub sizes: HashMap<LayoutPick, [f32; 2]>,
    pub canvas_w: f32,
    /// How wide the groups of the standard controls are.
    pub groups_w: Option<f32>,
    /// Physical pixels to a point, of the screen the designer is on.
    pub pixel_ratio: f32,
    pub tab: LayoutTab,
    /// Where the Add list is open over the designer, in window points.
    pub add_at: Option<[f32; 2]>,
    pub fields: HashMap<String, LayoutField>,
    /// The colour field whose picker shows.
    pub colour_open: String,
    /// The text label edited on the canvas.
    pub label_edit: Option<(usize, TextEdit)>,
    pub clip: Option<LayoutClip>,
    /// What a background had as another type, by its layer and that type, for changing it back.
    pub background_was: HashMap<(i64, String), Value>,
    pub image_pick: Option<LayoutImagePick>,
    pub image_category: String,
    /// The Browse request whose image is awaited, and where it goes.
    pub image_browse: Option<(String, LayoutTextCommit)>,
    pub undo: Vec<Value>,
    pub redo: Vec<Value>,
    /// The last edit's name and time: a run of the same edit is one undo step.
    pub last_edit: Option<(String, Instant)>,
    /// The layout as a drag found it.
    pub drag_from: Option<Value>,
    /// The size of what is dragged, as the drag found it.
    pub drag_size: [f64; 2],
    /// The lines the drag has lined something up with, across and down, in the layout's pixels.
    pub guides: [Option<f64>; 2],
    /// Set while the thumbnail of a layout being saved is drawn.
    pub thumbnail_since: Option<Instant>,
    /// When its pictures were first found read, and whether it has been asked for.
    pub thumbnail_read: Option<Instant>,
    pub thumbnail_asked: bool,
    /// When the save went to the engine, and the layout as it went, until the engine answers.
    pub save_sent: Option<Instant>,
    pub sent_doc: Option<Value>,
    pub saving: bool,
    /// Save once more when this save is done, for what was changed since it went.
    pub save_again: bool,
    /// The save was asked for by closing.
    pub close_after_save: bool,
    /// Why the last save failed, in words.
    pub save_error: String,
    /// The effect's model and IR slots, for the controls that place one.
    pub resource_slots: Vec<crate::layouts::LayoutResourceSlot>,
    /// The effect the designer was opened from, which shows the layout once it is saved, and the
    /// preset that was open.
    pub shown_on: Option<(GraphNode, String)>,
}

impl Default for LayoutDesignerState {
    fn default() -> Self {
        Self {
            open: false,
            doc: serde_json::json!({}),
            saved_doc: Value::Null,
            fallback_name: String::new(),
            preview: false,
            size_preview: None,
            zoom: 1.0,
            pan: [0.0; 2],
            room: [0.0; 4],
            fitted: true,
            pan_from: None,
            show_grid: true,
            selected: LayoutPick::Layout,
            reveal: false,
            sizes: HashMap::new(),
            canvas_w: 0.0,
            groups_w: None,
            pixel_ratio: 1.0,
            tab: LayoutTab::Properties,
            add_at: None,
            fields: HashMap::new(),
            colour_open: String::new(),
            label_edit: None,
            clip: None,
            background_was: HashMap::new(),
            image_pick: None,
            image_category: "all".to_string(),
            image_browse: None,
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: None,
            drag_from: None,
            drag_size: [0.0; 2],
            guides: [None; 2],
            thumbnail_since: None,
            thumbnail_read: None,
            thumbnail_asked: false,
            save_sent: None,
            sent_doc: None,
            saving: false,
            save_again: false,
            close_after_save: false,
            save_error: String::new(),
            resource_slots: Vec::new(),
            shown_on: None,
        }
    }
}
