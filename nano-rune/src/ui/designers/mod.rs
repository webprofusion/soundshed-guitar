mod blend_add_models;
mod blend_edit_state;
mod blend_editor;
mod blend_editor_run;
mod blend_editor_table;
mod composite_editor;
mod composite_rows;
mod composite_run;
mod layout_backdrop_props;
mod layout_colour;
mod layout_commands;
mod layout_designer;
mod layout_drag;
mod layout_edits;
mod layout_element_props;
mod layout_geometry;
mod layout_image_library;
mod layout_images;
mod layout_inspector;
mod layout_keys;
mod layout_layers;
mod layout_picker;
mod layout_props;
mod layout_requirements;
mod layout_save;
mod layout_serialization;
mod layout_size_preview;
mod layout_stage;
mod layout_toolbar;
mod layout_viewport;
mod open_actions;
mod wasm_designer;

pub use blend_add_models::build_add_models_overlay;
pub use blend_editor::build_blend_editor_modal_overlay;
pub use blend_editor_run::{
    BlendEdit, blend_deleted, open_blend_editor, open_blend_editor_for_node, poll_blend_editor,
    request_close_blend_editor, save as save_open_blend, split_blend_voicings,
};
pub use composite_editor::build_composite_editor_modal_overlay;
pub use composite_run::{
    open_composite_editor_for_active, poll_composite_editor, request_close_composite_editor, save_open_composite,
};
use layout_commands::{copy_selected, cut_selected, duplicate_selected, open_add_list, open_element_menu, paste};
pub use layout_designer::{build_layout_designer_modal_overlay, layout_designer_overlays};
pub use layout_edits::layout_designer_in_use;
use layout_edits::*;
pub use layout_image_library::take_browsed_layout_image;
use layout_images::{fit_frames, image_shape, strip_for};
pub use layout_keys::{layout_designer_escape, layout_designer_key};
use layout_props::*;
use layout_requirements::stamped;
pub use layout_save::{poll_layout_designer, save_layout_and_close as save_open_layout, take_save_answer};
pub use layout_serialization::load_imported_layout_into_designer;
use layout_serialization::*;
use open_actions::*;
pub use open_actions::{
    export_blend, open_layout_copy, open_layout_designer_for, open_layout_designer_from, request_close_layout_designer,
    reset_layout_designer_in_place,
};
pub use wasm_designer::{build_wasm_designer_modal_overlay, save_custom_effect};

use crate::app_state::{AppState, OpenForm};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::layout_rules::iso_now;
use crate::layouts::LayoutTextLabel;
use crate::model_ext::{BlendDefinition, CompositeExposedParam, CompositeExposedResource};
use crate::text_field::TextEdit;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::fit_row::{fit_row, icon_or_narrow};
use crate::ui::layout_art;
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button, toggle_switch};
use crate::ui_shared;
use rune::{Color, Cursor, Drag, El, Phase, Tx, col, el, row, spacer, text, text_input};
use serde_json::json;
