mod blend_editor;
mod blend_editor_matrix;
mod composite_editor;
mod composite_param_row;
mod layout_designer;
mod layout_inspector;
mod layout_picker;
mod layout_requirements;
mod layout_serialization;
mod layout_stage;
mod open_actions;
mod wasm_designer;

pub use blend_editor::build_blend_editor_modal_overlay;
pub use composite_editor::build_composite_editor_modal_overlay;
pub use layout_designer::build_layout_designer_modal_overlay;
use layout_requirements::stamped;
pub use layout_serialization::load_imported_layout_into_designer;
use layout_serialization::*;
use open_actions::*;
pub use open_actions::{
    open_blend_editor, open_composite_editor_for_active, open_layout_copy, open_layout_designer_for,
    request_close_blend_editor, request_close_composite_editor, request_close_layout_designer,
    reset_layout_designer_in_place,
};
pub use wasm_designer::build_wasm_designer_modal_overlay;

use crate::app_state::AppState;
use crate::i18n::{tr, tr_args, tr_upper};
use crate::layout_rules::iso_now;
use crate::layouts::{LayoutOverlay, LayoutTextLabel};
use crate::model::Page;
use crate::model_ext::{BlendDefinition, BlendModelMapping, CompositeExposedParam, CompositeExposedResource};
use crate::text_field::TextEdit;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::fit_row::{fit_row, icon_or_narrow, narrow_icon};
use crate::ui::widgets::{ButtonLook, h_slider, icon_el, skinned_button, toggle_switch};
use crate::ui_shared;
use rune::{Color, Cursor, Drag, El, Phase, ScrollSpec, SurfaceFit, Tx, col, el, row, spacer, text, text_input};
use serde_json::json;
