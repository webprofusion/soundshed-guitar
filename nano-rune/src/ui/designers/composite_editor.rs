//! The composite editor: the web UI's Properties tab for the composite open in the chain, and the
//! same form to save a chain as a new composite.

use super::composite_rows::{param_row, quick_list, resource_row};
use super::composite_run::*;
use super::*;
use crate::app_state::DropdownItem;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::widgets::dropdown;

const CATEGORIES: [(&str, &str); 9] = [
    ("channel", "common.channelStrip"),
    ("amp", "common.amplifier"),
    ("cab", "common.cabinet"),
    ("dynamics", "common.dynamics"),
    ("eq", "common.equalizer"),
    ("modulation", "common.modulation"),
    ("delay", "common.delay"),
    ("reverb", "common.reverb"),
    ("utility", "common.utility"),
];

pub fn build_composite_editor_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.composite_editor.open {
        return el();
    }

    let ce = &*s.composite_editor;
    let wrong = problem(&current(s));
    let title = if ce.id.is_empty() {
        tr("composites.newCompositeEffect").to_string()
    } else {
        tr_args("common.composite2", &[("name", &ce.name.text.trim())])
    };
    let head = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            text(title)
                .font(theme.title_font(15.0))
                .color(theme.modal_text())
                .truncate()
                .min_w(0.0),
        )
        .child(spacer())
        .children(
            (!ce.id.is_empty() && s.client.ext.feature_enabled("effectLayouts")).then(|| {
                skinned_button(
                    "ce/design-layout",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-theme"),
                    Some(tr("common.design")),
                    None,
                    24.0,
                    10.0,
                    false,
                    design_layout,
                )
                .help(tr("effects.designACustomLayoutFor"))
            }),
        )
        .child(
            skinned_button(
                "ce/x",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(24.0),
                24.0,
                12.0,
                false,
                request_close_composite_editor,
            )
            .help(tr("common.close")),
        );

    let mut params = col().w_full().gap(4.0);

    for (i, p) in ce.params.iter().enumerate() {
        params = params.child(param_row(s, theme, i, p));
    }

    if ce.params.is_empty() {
        params = params.child(empty(
            theme,
            [
                "composites.noExposedParametersClick",
                "common.exposeParameter",
                "composites.toSurfaceAnInnerKnob",
            ],
        ));
    }

    let mut resources = col().w_full().gap(4.0);

    for (i, r) in ce.resources.iter().enumerate() {
        resources = resources.child(resource_row(s, theme, i, r));
    }

    if ce.resources.is_empty() {
        resources = resources.child(empty(
            theme,
            [
                "composites.noExposedResourcesClick",
                "common.exposeResource",
                "composites.toSurfaceAnInnerModel",
            ],
        ));
    }

    // One scroll for everything: the lists take the room they need.
    let body = col()
        .key("ce/body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(10.0)
        .pr(SCROLL_BAR_W)
        .scroll_with_bar(theme)
        .child(meta(s, theme))
        .child(section(
            theme,
            "effects.exposedParameters",
            "effects.selectWhichInnerParametersAre",
        ))
        .child(params)
        .child(row().child(add_button(
            s,
            theme,
            "ce/add-param",
            "common.exposeParameter",
            add_param,
        )))
        .child(section(
            theme,
            "effects.exposedResources",
            "effects.surfaceModelIrOrModule",
        ))
        .child(resources)
        .child(row().child(add_button(
            s,
            theme,
            "ce/add-res",
            "common.exposeResource",
            add_resource,
        )))
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(quick_list(s, theme));

    let card = col()
        .key("comp-ed/card")
        .w(s.fit_w(980.0))
        .h(s.fit_h((s.viewport[1] - 40.0).clamp(440.0, 860.0)))
        .padding(18.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(head)
        .child(body)
        .children(wrong.as_ref().map(|why| {
            el().w_full()
                .px(8.0)
                .py(5.0)
                .radius(6.0)
                .fill(set_alpha(theme.error(), 0.14))
                .border(1.0, set_alpha(theme.error(), 0.5))
                .child(text(why.as_str()).font(theme.ui_font(10.5, 600.0)).color(theme.error()))
        }))
        .child(footer(s, theme, ce.name.text.trim().is_empty() || wrong.is_some()));

    el().key("comp-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(request_close_composite_editor)
        .child(card)
}

fn section(theme: &Theme, title: &str, hint: &str) -> El {
    col()
        .w_full()
        .gap(2.0)
        .child(
            text(tr(title))
                .font(theme.ui_font(12.0, 700.0))
                .color(theme.modal_text()),
        )
        .child(
            text(tr(hint))
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.modal_text_muted())
                .w_full()
                .wrap(),
        )
}

fn empty(theme: &Theme, words: [&str; 3]) -> El {
    el().w_full().px(8.0).py(8.0).child(
        text(format!("{} {} {}", tr(words[0]), tr(words[1]), tr(words[2])))
            .font(theme.ui_font(11.0, 400.0))
            .color(theme.modal_text_muted())
            .w_full()
            .wrap(),
    )
}

fn add_button(s: &AppState, theme: &Theme, key: &str, words: &str, add: fn(&mut AppState)) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        ButtonLook::Edged,
        None,
        Some(tr(words)),
        None,
        26.0,
        10.5,
        false,
        add,
    )
}

/// Name, category, description, author and tags.
fn meta(s: &AppState, theme: &Theme) -> El {
    let ce = &*s.composite_editor;
    let field = |label: &str, placeholder: &str, edit: &TextEdit, at: fn(&mut AppState) -> &mut TextEdit| {
        labelled(
            theme,
            label,
            row()
                .w_full()
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(edit, theme.ui_font(11.5, 500.0))
                        .key(format!("ce/meta/{label}"))
                        .single_line()
                        .label(tr(label))
                        .placeholder(tr(placeholder), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(move |s: &mut AppState| at(s)),
                ),
        )
    };
    // One from elsewhere is shown as it is, not as one of these.
    let chosen = CATEGORIES.iter().position(|c| c.0 == ce.category);
    let items = CATEGORIES
        .iter()
        .enumerate()
        .map(|(i, c)| DropdownItem::new(tr(c.1), chosen == Some(i)))
        .collect();
    let category = dropdown(
        "ce/category",
        s,
        theme,
        chosen.map_or(ce.category.as_str(), |i| tr(CATEGORIES[i].1)),
        None,
        28.0,
        items,
        |s, i| {
            if let Some(c) = CATEGORIES.get(i) {
                s.composite_editor.category = c.0.to_string();
            }
        },
    )
    .w_full();
    let line = || row().w_full().gap(10.0);
    col()
        .w_full()
        .gap(8.0)
        .child(
            line()
                .child(field("common.name", "common.effectName", &ce.name, |s| {
                    &mut s.composite_editor.name
                }))
                .child(labelled(theme, "common.fxCategory", category))
                .child(field("common.author", "common.authorName", &ce.author, |s| {
                    &mut s.composite_editor.author
                })),
        )
        .child(
            line()
                .child(field("common.description", "effects.description", &ce.desc, |s| {
                    &mut s.composite_editor.desc
                }))
                .child(field("common.tags", "common.commaSeparatedTags", &ce.tags, |s| {
                    &mut s.composite_editor.tags
                })),
        )
}

fn labelled(theme: &Theme, label: &str, control: El) -> El {
    col()
        .grow(1.0)
        .w(0.0)
        .min_w(0.0)
        .gap(3.0)
        .child(
            text(tr(label))
                .font(theme.ui_font(10.0, 500.0))
                .color(theme.modal_text_secondary()),
        )
        .child(control)
}

fn footer(s: &AppState, theme: &Theme, cannot_save: bool) -> El {
    fit_row(s, "ce/foot", || {
        let button =
            |key: &str, look: ButtonLook, icon: Option<&str>, words: &str, off: bool, press: fn(&mut AppState)| {
                skinned_button(
                    key,
                    theme,
                    &s.assets,
                    look,
                    icon,
                    Some(words),
                    None,
                    28.0,
                    11.0,
                    off,
                    press,
                )
            };
        row()
            .justify_end()
            .gap(8.0)
            .child(button(
                "ce/cancel-edit",
                ButtonLook::Edged,
                None,
                tr("common.close"),
                false,
                request_close_composite_editor,
            ))
            .children((!s.composite_editor.id.is_empty()).then(|| {
                button(
                    "ce/save-new",
                    ButtonLook::Edged,
                    icon_or_narrow("ui-save", "ui-copy"),
                    tr("app.saveAsNew"),
                    cannot_save,
                    |s| save(s, true),
                )
            }))
            .child(button(
                "ce/save",
                ButtonLook::Primary,
                Some("ui-save"),
                tr("common.saveComposite"),
                cannot_save,
                |s| save(s, false),
            ))
    })
}

/// The layout designer on the composite's default layout, or on a new one.
fn design_layout(s: &mut AppState) {
    let id = s.composite_editor.id.clone();

    if !s.client.ext.composites.iter().any(|c| c.id == id) {
        s.client.set_toast(format!(
            "{}: {}",
            tr("composites.saveCompositeFirst"),
            tr("composites.saveTheCompositeSoIts")
        ));
        return;
    }

    commit_cells(s);
    let kind = format!("composite:{id}");
    let layouts = s.client.ext.layout_library.by_effect_type.get(&kind.to_lowercase());
    let layout_id = layouts
        .and_then(|l| l.iter().find(|e| e.is_default).or(l.first()))
        .map(|e| e.layout_id.clone())
        .unwrap_or_default();
    s.composite_editor.open = false;
    open_layout_designer_for(s, &kind, "", &layout_id, "");
}
