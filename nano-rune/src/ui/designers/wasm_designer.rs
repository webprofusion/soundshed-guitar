use super::*;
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
                .child(skinned_button(
                    "wd/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| s.wasm_designer.open = false,
                )),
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
                .flex_wrap()
                .gap(8.0)
                .child(skinned_button(
                    "wd/imp",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-folder"),
                    Some(tr("app.importBundle")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| {
                        let nid = s.wasm_designer.node_id.clone();
                        s.proto.import_generated_custom_effect(&nid);
                    },
                ))
                .child({
                    let wasm_path: Option<String> = s
                        .client
                        .active_preset
                        .as_ref()
                        .and_then(|p| p.graph.find_node(&s.wasm_designer.node_id))
                        .and_then(|n| n.resource_at(0))
                        .and_then(|r| {
                            if !r.file_path.is_empty() {
                                Some(r.file_path.clone())
                            } else {
                                s.client
                                    .find_library_resource("wasm", &r.resource_id)
                                    .map(|lr| lr.file_path.clone())
                            }
                        })
                        .filter(|p| !p.is_empty() && std::path::Path::new(p).is_file());
                    let has_wasm = wasm_path.is_some();
                    skinned_button(
                        "wd/exp",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-save"),
                        Some(tr("app.exportBundle")),
                        None,
                        26.0,
                        10.0,
                        s.wasm_designer.name.text.trim().is_empty() || !has_wasm,
                        move |s| {
                            let Some(ref wp) = wasm_path else { return };
                            let Ok(wasm_bytes) = std::fs::read(wp) else {
                                s.client.set_toast(tr("library.fileNotFound").to_string());
                                return;
                            };
                            let name = s.wasm_designer.name.text.trim().to_string();
                            let tags: Vec<String> = s
                                .wasm_designer
                                .tags
                                .text
                                .split(',')
                                .map(|t| t.trim().to_string())
                                .filter(|t| !t.is_empty())
                                .collect();
                            let manifest = json!({
                                "formatVersion": 1,
                                "name": name,
                                "category": s.wasm_designer.category,
                                "description": s.wasm_designer.desc.text.trim(),
                                "tags": tags,
                                "wasmFile": "effect.wasm",
                            });
                            let m_bytes = serde_json::to_vec_pretty(&manifest).unwrap_or_default();
                            let zip_bytes = crate::protocol_ext::write_namz_archive(&[
                                ("manifest.json", &m_bytes),
                                ("effect.wasm", &wasm_bytes),
                            ]);
                            let safe: String = name
                                .chars()
                                .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
                                .collect();
                            let stem = if safe.is_empty() {
                                "custom_effect"
                            } else {
                                safe.as_str()
                            };
                            s.proto.export_generated_custom_effect_bundle(
                                &format!("{stem}.custom-effect.zip"),
                                &zip_bytes,
                            );
                        },
                    )
                })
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
                    |s| s.wasm_designer.open = false,
                ))
                .child(skinned_button(
                    "wd/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("app.saveToLibrary")),
                    None,
                    28.0,
                    11.0,
                    s.wasm_designer.name.text.trim().is_empty(),
                    |s| {
                        let nid = s.wasm_designer.node_id.clone();
                        let name = s.wasm_designer.name.text.trim().to_string();
                        let cat = s.wasm_designer.category.clone();
                        let desc = s.wasm_designer.desc.text.trim().to_string();
                        let tags: Vec<String> = s
                            .wasm_designer
                            .tags
                            .text
                            .split(',')
                            .map(|t| t.trim().to_string())
                            .filter(|t| !t.is_empty())
                            .collect();
                        s.proto.save_current_custom_effect(&nid, &name, &cat, &desc, &tags);
                        s.wasm_designer.open = false;
                    },
                )),
        );

    el().key("wasm-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.wasm_designer.open = false)
        .child(card)
}
