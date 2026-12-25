use super::layout_images::build_image_library;
use super::layout_keys::toggle_preview;
use super::layout_layers::build_layers;
use super::layout_picker::build_layout_add;
use super::layout_save::{build_thumbnail, duplicate_layout, export_layout, save_layout};
use super::*;
use crate::app_state::LayoutPick;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use std::rc::Rc;

const RAIL_W: f32 = 184.0;
const PANEL_W: f32 = 284.0;
const PADDING: f32 = 14.0;
/// The narrowest card with its tools, canvas and properties side by side.
const THREE_PANE_W: f32 = 860.0;

fn card_size(s: &AppState) -> [f32; 2] {
    [s.fit_w(1400.0), s.fit_h((s.viewport[1] - 32.0).clamp(520.0, 1000.0))]
}

/// The room the canvas has, for the zoom a layout opens at.
pub(super) fn canvas_room(s: &AppState) -> [f32; 2] {
    let [w, h] = card_size(s);

    if w >= THREE_PANE_W {
        [w - PADDING * 2.0 - RAIL_W - PANEL_W - 44.0, h - 190.0]
    } else {
        [w - PADDING * 2.0 - 8.0, h * 0.6]
    }
}

pub fn build_layout_designer_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.layout_designer.open {
        return el();
    }

    let ld = &*s.layout_designer;
    let [modal_w, modal_h] = card_size(s);
    let three_pane = modal_w >= THREE_PANE_W;
    let title = text(ld.title.as_str())
        .font(theme.title_font(15.0))
        .color(theme.modal_text())
        .min_w(0.0)
        .truncate();
    let close = skinned_button(
        "ld/x",
        theme,
        &s.assets,
        ButtonLook::Tool,
        Some("ui-close"),
        None,
        Some(24.0),
        24.0,
        12.0,
        false,
        request_close_layout_designer,
    )
    .help(tr("layouts.closeTheLayoutDesignerEsc"));
    let card = col()
        .key("ld/card")
        .w(modal_w)
        .h(modal_h)
        .padding(PADDING)
        .gap(8.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(title)
                .child(spacer())
                .child(close),
        )
        .child(toolbar(s, theme))
        .child(body(s, theme, three_pane))
        .children((!ld.save_error.is_empty()).then(|| {
            el().w_full()
                .px(8.0)
                .py(5.0)
                .radius(6.0)
                .fill(set_alpha(theme.error(), 0.14))
                .border(1.0, theme.error())
                .child(
                    text(tr_args("layouts.layoutNotSaved", &[("message", &ld.save_error)]))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.error()),
                )
        }))
        .child(footer(s, theme));

    el().key("ld/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(request_close_layout_designer)
        .children(build_thumbnail(s, theme))
        .child(card)
        .children(layout_stage::build_size_preview(s, theme))
        .children(build_image_library(s, theme))
}

fn toolbar(s: &AppState, theme: &Theme) -> El {
    let ld = &*s.layout_designer;
    let props = Props::new(s, theme);
    let words = |label: &str| {
        text(label)
            .font(theme.ui_font(10.5, 500.0))
            .color(theme.modal_text_secondary())
    };
    let tool =
        |key: &str, look: ButtonLook, icon: Option<&str>, label: Option<&str>, off: bool, press: fn(&mut AppState)| {
            let w = label.is_none().then_some(26.0);
            skinned_button(key, theme, &s.assets, look, icon, label, w, 26.0, 10.5, off, press)
        };
    let lit = |on: bool| if on { ButtonLook::Active } else { ButtonLook::Edged };
    let steps = |count: usize, none: &str, some: &str| {
        if count == 0 {
            tr(none).to_string()
        } else {
            tr_args(some, &[("count", &count)])
        }
    };
    let name = || {
        props
            .field(
                "ld/name",
                tr("layouts.name"),
                // One never named has its effect's name, which its next save writes.
                match str_at(&ld.doc, "/name") {
                    "" => ld.fallback_name.as_str(),
                    name => name,
                },
                tr("layouts.untitledLayout"),
                Rc::new(|s, typed| {
                    let name = match typed.trim() {
                        "" => s.layout_designer.fallback_name.clone(),
                        name => name.to_string(),
                    };

                    edit(s, "", |doc| put(doc, "/name", Some(json!(name))));
                }),
            )
            .help(tr("layouts.layoutNameShownInThe"))
    };
    let side = |axis: &'static str, at: usize| {
        let range = if at == 0 {
            crate::layouts::LAYOUT_WIDTH_RANGE
        } else {
            crate::layouts::LAYOUT_HEIGHT_RANGE
        };
        let field = props.number_with(
            &format!("/dimensions/{axis}"),
            axis,
            Some(canvas_size(&ld.doc)[at]),
            Num::range(f64::from(range.0), f64::from(range.1)),
            "",
            move |doc, v| set_dimension(doc, axis, v),
        );
        el().w(58.0).child(field)
    };
    let default_controls = bool_at(&ld.doc, "/useDefaultControls") == Some(true);
    fit_row(s, "ld/head", || {
        row()
            .gap(6.0)
            .center_y()
            .child(words(tr("layouts.name")))
            .child(el().w(190.0).child(name()))
            .child(words(tr("layouts.size")))
            .child(side("width", 0))
            .child(words("×"))
            .child(side("height", 1))
            .child(
                tool(
                    "ld/h-undo",
                    ButtonLook::Tool,
                    Some("ui-undo"),
                    None,
                    ld.undo.is_empty(),
                    |s| step_ld_undo(s, false),
                )
                .help(steps(ld.undo.len(), "layouts.undoCtrlZ", "layouts.undoCtrlZSteps")),
            )
            .child(
                tool(
                    "ld/h-redo",
                    ButtonLook::Tool,
                    Some("ui-redo"),
                    None,
                    ld.redo.is_empty(),
                    |s| step_ld_undo(s, true),
                )
                .help(steps(ld.redo.len(), "layouts.redoCtrlY", "layouts.redoCtrlYSteps")),
            )
            .child(
                tool(
                    "ld/snap",
                    lit(ld.show_grid),
                    Some("ui-grid"),
                    Some(tr("layouts.grid")),
                    false,
                    |s| s.layout_designer.show_grid = !s.layout_designer.show_grid,
                )
                .help(tr("layouts.toggleGridG")),
            )
            .child(
                tool(
                    "ld/mode-prev",
                    lit(ld.preview),
                    Some("ui-eye"),
                    Some(tr("common.preview")),
                    false,
                    toggle_preview,
                )
                .help(tr("layouts.previewModeP")),
            )
            .child(
                toggle_switch("ld/def-ctrl", theme, default_controls, false, |s| {
                    select(s, LayoutPick::Layout);
                    edit(s, "", |doc| {
                        let on = bool_at(doc, "/useDefaultControls") == Some(true);
                        put(doc, "/useDefaultControls", Some(json!(!on)));
                    });
                })
                .label(tr("layouts.defaultControls")),
            )
            .child(words(tr("layouts.defaultControls")))
            .child(tool(
                "ld/reset",
                ButtonLook::Edged,
                Some("ui-reset"),
                Some(tr("common.reset")),
                false,
                reset_layout_designer_in_place,
            ))
            .child(
                tool("ld/z-", ButtonLook::Tool, Some("ui-zoom-out"), None, false, |s| {
                    layout_stage::step_zoom(s, false)
                })
                .help(tr("layouts.zoomOut")),
            )
            .child(
                tool(
                    "ld/z1",
                    ButtonLook::Tool,
                    None,
                    Some(&format!("{:.0}%", ld.zoom * 100.0)),
                    false,
                    |s| layout_stage::set_zoom(s, 1.0),
                )
                .help(tr("layouts.resetZoomTo100")),
            )
            .child(
                tool("ld/z+", ButtonLook::Tool, Some("ui-zoom-in"), None, false, |s| {
                    layout_stage::step_zoom(s, true)
                })
                .help(tr("layouts.zoomIn")),
            )
    })
}

fn body(s: &AppState, theme: &Theme, three_pane: bool) -> El {
    let ld = &*s.layout_designer;
    let heading = |words: &str| {
        text(words.to_uppercase())
            .font(theme.ui_font(9.0, 700.0).tracking(0.8))
            .color(theme.modal_text_muted())
    };
    let panel = |w: f32| {
        col()
            .w(w)
            .min_w(w)
            .h_full()
            .min_h(0.0)
            .padding(8.0)
            .gap(6.0)
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
    };
    let stage = layout_stage::build_layout_stage(s, theme);
    let hidden = ld.preview && s.client.active_preset.is_some() && !layout_stage::previews_live(s);
    let note = hidden.then(|| {
        text(tr("app.addThisEffectToThe"))
            .font(theme.ui_font(10.5, 500.0))
            .color(theme.modal_text_muted())
    });
    let room = canvas_room(s);
    let wide = canvas_size(&ld.doc)[0] as f32 * ld.zoom > room[0];
    let line = row().w_full().min_w(0.0);
    let line = if wide {
        line.key("ld/stage-wide").scroll_x().child(stage)
    } else {
        line.justify_center().child(stage)
    };
    let canvas = col()
        .w_full()
        .padding(8.0)
        .gap(6.0)
        .items_center()
        .child(line)
        .children(note);

    if !three_pane {
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(8.0)
            .key("ld/scroll")
            .scroll_with_bar(theme)
            .child(canvas)
            .children((!ld.preview).then(|| {
                col()
                    .w_full()
                    .gap(8.0)
                    .child(heading(tr("common.properties")))
                    .child(layout_inspector::build_layout_inspector(s, theme))
                    .child(heading(tr("common.layers")))
                    .child(build_layers(s, theme))
                    .child(build_layout_add(s, theme))
            }));
    }

    let canvas = col()
        .key("ld/stage")
        .grow(1.0)
        .w(0.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .radius(8.0)
        .fill(theme.surface())
        .border(1.0, theme.modal_border())
        .scroll(ScrollSpec::default())
        .child(canvas);
    let out = row().w_full().grow(1.0).min_h(0.0).gap(10.0);

    if ld.preview {
        return out.child(canvas);
    }

    let scrolled = |key: &str, child: El| col().key(key).w_full().min_h(0.0).pr(SCROLL_BAR_W).scroll_with_bar(theme).child(child);
    out.child(panel(RAIL_W).child(scrolled("ld/rail", build_layout_add(s, theme)).grow(1.0)))
        .child(canvas)
        .child(
            panel(PANEL_W)
                .child(heading(tr("common.layers")))
                .child(scrolled("ld/layers", build_layers(s, theme)).max_h(card_size(s)[1] * 0.3))
                .child(el().w_full().h(1.0).fill(theme.modal_border()))
                .child(heading(tr("common.properties")))
                .child(scrolled("ld/props", layout_inspector::build_layout_inspector(s, theme)).grow(1.0)),
        )
}

fn footer(s: &AppState, theme: &Theme) -> El {
    let ld = &*s.layout_designer;
    let own = str_at(&ld.doc, "/layoutId");
    let saved = !own.is_empty()
        && s.client
            .ext
            .layout_library
            .by_effect_type
            .values()
            .flatten()
            .any(|e| !e.is_factory && e.layout.layout_id == own);
    let button = |key: &str, look: ButtonLook, icon: Option<&str>, label: &str, off: bool, press: fn(&mut AppState)| {
        skinned_button(
            key,
            theme,
            &s.assets,
            look,
            icon,
            Some(label),
            None,
            28.0,
            11.0,
            off,
            press,
        )
    };
    fit_row(s, "ld/foot", || {
        row()
            .gap(8.0)
            .child(button(
                "ld/export",
                ButtonLook::Edged,
                Some("ui-upload"),
                tr("layouts.export"),
                false,
                export_layout,
            ))
            .child(button(
                "ld/import",
                ButtonLook::Edged,
                Some("ui-folder"),
                tr("common.import"),
                false,
                |s| {
                    commit_fields(s);
                    s.proto.import_effect_layout(&crate::layout_rules::new_id("layout"));
                },
            ))
            .child(button(
                "ld/dup",
                ButtonLook::Edged,
                Some("ui-copy"),
                tr("common.duplicate"),
                false,
                duplicate_layout,
            ))
            .child(spacer())
            .child(button(
                "ld/del-lay",
                ButtonLook::Danger,
                Some("ui-trash"),
                tr("common.delete"),
                !saved || ld.saving,
                ask_delete,
            ))
            .child(button(
                "ld/cancel",
                ButtonLook::Edged,
                None,
                tr("common.cancel"),
                false,
                request_close_layout_designer,
            ))
            .child(button(
                "ld/save",
                ButtonLook::Primary,
                Some("ui-save"),
                tr(if ld.saving {
                    "common.saving"
                } else {
                    "common.saveLayout"
                }),
                ld.saving,
                save_layout,
            ))
    })
}

fn ask_delete(s: &mut AppState) {
    let ld = &*s.layout_designer;
    let at = |key: &str| str_at(&ld.doc, key).to_string();
    let (name, action) = (
        if at("/name").is_empty() {
            ld.fallback_name.clone()
        } else {
            at("/name")
        },
        crate::app_state::ConfirmAction::DeleteLayout(at("/effectType"), at("/layoutId"), at("/blendId")),
    );
    s.ask_confirm(
        tr("app.deleteCustomLayout"),
        tr_args("common.deleteLayout2", &[("name", &name)]),
        tr("common.delete"),
        action,
    );
}
