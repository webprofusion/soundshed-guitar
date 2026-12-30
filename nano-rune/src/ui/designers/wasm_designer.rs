use super::*;
use crate::ui::dialog::{Centred, close_button};
use crate::ui::scroll_bar::ScrollBar;

pub fn build_wasm_designer_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.wasm_designer.open {
        return el();
    }

    let cats = [
        "utility",
        "drive",
        "eq",
        "modulation",
        "delay",
        "reverb",
        "dynamics",
        "amp",
    ];
    let mut cat_row = row().w_full().gap(4.0).flex_wrap();

    for c in cats {
        let active = s.wasm_designer.category == c;
        cat_row = cat_row.child(skinned_button(
            &format!("wd/cat/{c}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(c),
            None,
            22.0,
            9.5,
            false,
            move |s| {
                s.wasm_designer.category = c.to_string();
            },
        ));
    }

    let card = col()
        .key("wasm-ed/card")
        .w(s.fit_w(540.0))
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("app.saveCustomWasmEffect"))
                        .font(theme.title_font(14.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(close_button(s, theme, "wd/x", |s| s.close_form(OpenForm::CustomEffect))),
        )
        .child(
            row()
                .w_full()
                .h(30.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.wasm_designer.name, theme.ui_font(12.0, 600.0))
                        .single_line()
                        .label(tr("app.customEffectName"))
                        .help(tr("app.customEffectName"))
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.wasm_designer.name),
                ),
        )
        .child(cat_row)
        .child(
            row()
                .w_full()
                .h(30.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.wasm_designer.desc, theme.ui_font(11.5, 400.0))
                        .single_line()
                        .label(tr("common.description"))
                        .help(tr("common.description"))
                        .placeholder(tr("app.describeYourWasmEffect"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.wasm_designer.desc),
                ),
        )
        .child(
            row()
                .w_full()
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.wasm_designer.tags, theme.ui_font(11.0, 400.0))
                        .single_line()
                        .label(tr("common.commaSeparatedTags"))
                        .help(tr("common.commaSeparatedTags"))
                        .placeholder(tr("app.tagsEGFuzzVintage"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.wasm_designer.tags),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(spacer())
                .child(skinned_button(
                    "wd/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| s.close_form(OpenForm::CustomEffect),
                ))
                .child(skinned_button(
                    "wd/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("common.save")),
                    None,
                    28.0,
                    11.0,
                    s.wasm_designer.name.text.trim().is_empty(),
                    save_custom_effect,
                )),
        );

    el().key("wasm-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center_in_reach(s)
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.close_form(OpenForm::CustomEffect))
        .child(card)
}

pub fn save_custom_effect(s: &mut AppState) {
    let d = &s.wasm_designer;
    let name = d.name.text.trim().to_string();

    if name.is_empty() {
        return;
    }

    let tags: Vec<String> = d
        .tags
        .text
        .split(',')
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    s.proto
        .save_current_custom_effect(&d.node_id, &name, &d.category, d.desc.text.trim(), &tags);
    s.wasm_designer.open = false;
}
