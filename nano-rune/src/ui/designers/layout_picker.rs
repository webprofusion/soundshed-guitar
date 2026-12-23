use super::*;

pub(super) fn build_layout_add_and_img_picker(s: &AppState, theme: &Theme) -> (El, El) {
    // Add elements & unplaced parameters bar
    let mut add_bar = row()
        .w_full()
        .gap(4.0)
        .flex_wrap()
        .center_y()
        .child(skinned_button(
            "ld/add-lbl",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(tr("common.textLabel")),
            None,
            20.0,
            9.0,
            false,
            |s| {
                push_ld_undo(s);
                let n = s.layout_designer.text_labels.len();
                s.layout_designer.text_labels.push(LayoutTextLabel {
                    id: crate::layout_rules::new_id("label"),
                    text: tr("common.title").to_string(),
                    x: 24.0,
                    y: 20.0 + (n as f32 * 22.0),
                    font_size: 16.0,
                    bold: true,
                    color: "#ffffff".to_string(),
                    align: "left".to_string(),
                    font_family: String::new(),
                });
                s.layout_designer.selected_kind = "label".to_string();
                s.layout_designer.selected_idx = Some(n);
                s.layout_designer.label_text_edit = TextEdit::new(tr("common.title"));
            },
        ))
        .child(skinned_button(
            "ld/add-rect",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(tr("app.rectOverlay")),
            None,
            20.0,
            9.0,
            false,
            |s| {
                push_ld_undo(s);
                let n = s.layout_designer.overlays.len();
                s.layout_designer.overlays.push(LayoutOverlay {
                    id: crate::layout_rules::new_id("overlay"),
                    x: 24.0,
                    y: 24.0,
                    width: 140.0,
                    height: 64.0,
                    visibility_mode: "always".to_string(),
                    toggle_bypass_on_click: false,
                    background_color: "#222733".to_string(),
                    background_opacity: 0.55,
                    border_color: "#60a5fa".to_string(),
                    border_width: 1.0,
                    border_radius: 8.0,
                    image_id: String::new(),
                    image_fit: "contain".to_string(),
                });
                s.layout_designer.selected_kind = "overlay".to_string();
                s.layout_designer.selected_idx = Some(n);
            },
        ))
        .child(skinned_button(
            "ld/add-bypass",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(tr("app.bypassFootswitch")),
            None,
            20.0,
            9.0,
            false,
            |s| {
                push_ld_undo(s);
                let n = s.layout_designer.overlays.len();
                s.layout_designer.overlays.push(LayoutOverlay {
                    id: crate::layout_rules::new_id("overlay"),
                    x: (s.layout_designer.w * 0.5 - 32.0).max(8.0),
                    y: (s.layout_designer.h - 72.0).max(8.0),
                    width: 64.0,
                    height: 64.0,
                    visibility_mode: "always".to_string(),
                    toggle_bypass_on_click: true,
                    background_color: "#ef4444".to_string(),
                    background_opacity: 0.25,
                    border_color: "#ef4444".to_string(),
                    border_width: 1.5,
                    border_radius: 32.0,
                    image_id: String::new(),
                    image_fit: "contain".to_string(),
                });
                s.layout_designer.selected_kind = "overlay".to_string();
                s.layout_designer.selected_idx = Some(n);
            },
        ));

    for (i, slot) in s.layout_designer.resource_slots.iter().enumerate() {
        if s.layout_designer.controls.iter().any(|c| c.0 == slot.key) {
            continue;
        }

        let key = slot.key.clone();
        let title = if s.layout_designer.resource_slots.len() == 1 {
            tr("app.resourcePicker").to_string()
        } else {
            slot.name.clone()
        };
        add_bar = add_bar.child(skinned_button(
            &format!("ld/add-res/{i}"),
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(&title),
            None,
            20.0,
            9.0,
            false,
            move |s| {
                push_ld_undo(s);
                s.layout_designer
                    .controls
                    .push((key.clone(), 24.0, 16.0 + i as f32 * 48.0, "dropdown".to_string()));
            },
        ));
    }

    if let Some(info) = s.client.find_effect_type(&s.layout_designer.effect_type) {
        for p in &info.parameters {
            if !s.layout_designer.controls.iter().any(|c| c.0 == p.key) {
                let pk = p.key.clone();
                let kind = if crate::model::is_switch_param(p) {
                    "toggle"
                } else {
                    "knob"
                };
                add_bar = add_bar.child(skinned_button(
                    &format!("ld/add/{pk}"),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-plus"),
                    Some(&p.name),
                    None,
                    22.0,
                    9.0,
                    false,
                    move |s| {
                        push_ld_undo(s);
                        let n = s.layout_designer.controls.len() as f32;
                        let (w, h) = (s.layout_designer.w, s.layout_designer.h);
                        s.layout_designer.controls.push((
                            pk.clone(),
                            (40.0 + (n % 5.0) * 96.0).min(w - 80.0),
                            (48.0 + (n / 5.0).floor() * 96.0).min(h - 72.0),
                            kind.to_string(),
                        ));
                    },
                ));
            }
        }
    }

    // Image Library Picker drawer (when toggled open)
    let img_picker = if s.layout_designer.img_picker_open {
        let cats = ["all", "backgrounds", "knobs", "switches", "overlays", "general"];
        let mut cat_bar = row().w_full().gap(4.0).center_y().flex_wrap().child(
            text(tr("app.imageLibrary"))
                .font(theme.ui_font(9.0, 700.0))
                .color(theme.accent()),
        );

        for c in cats {
            let active = s.layout_designer.img_cat == c;
            cat_bar = cat_bar.child(skinned_button(
                &format!("ld/ic/{c}"),
                theme,
                &s.assets,
                if active { ButtonLook::Active } else { ButtonLook::Tool },
                None,
                Some(c),
                None,
                18.0,
                8.5,
                false,
                move |s| {
                    s.layout_designer.img_cat = c.to_string();
                },
            ));
        }

        cat_bar = cat_bar
            .child(spacer())
            .child(skinned_button(
                "ld/ic-up",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-folder"),
                Some(tr("app.uploadNew")),
                None,
                20.0,
                9.0,
                false,
                |s| {
                    let lid = s.layout_designer.id.clone();
                    let tgt = s.layout_designer.img_target.clone();
                    s.proto.browse_layout_image(&lid, &tgt);
                },
            ))
            .child(skinned_button(
                "ld/ic-clr",
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(tr("app.clearBg")),
                None,
                20.0,
                9.0,
                s.layout_designer.bg_image_id.is_empty(),
                |s| {
                    push_ld_undo(s);
                    s.layout_designer.bg_image_id.clear();
                },
            ));
        let mut thumbs = row().w_full().gap(6.0).flex_wrap();

        for img in s
            .client
            .ext
            .layout_images
            .iter()
            .filter(|im| {
                s.layout_designer.img_cat == "all" || im.category.eq_ignore_ascii_case(&s.layout_designer.img_cat)
            })
            .take(24)
        {
            let iid = img.id.clone();
            let iid_cat = img.id.clone();
            let active = s.layout_designer.bg_image_id == img.id;
            let px_opt = s
                .proto
                .resolve_layout_image(&img.id)
                .and_then(|p| s.assets.image_abs_sized(&p, 72.0));
            let next_cat = if img.category == "backgrounds" {
                "general"
            } else {
                "backgrounds"
            };
            let mut tile = col()
                .key(format!("ld/img/{}", img.id))
                .w(88.0)
                .padding(4.0)
                .gap(3.0)
                .radius(6.0)
                .fill(if active { theme.accent_tint() } else { theme.input() })
                .border(1.0, if active { theme.accent() } else { theme.modal_border() })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    push_ld_undo(s);

                    if s.layout_designer.img_target == "overlay" && s.layout_designer.selected_kind == "overlay" {
                        if let Some(oi) = s.layout_designer.selected_idx
                            && let Some(ov) = s.layout_designer.overlays.get_mut(oi)
                        {
                            ov.image_id = iid.clone();
                        }
                    } else {
                        s.layout_designer.bg_image_id = iid.clone();
                    }
                });

            if let Some(px) = px_opt {
                tile = tile.child(
                    el().w(80.0)
                        .h(42.0)
                        .radius(4.0)
                        .clip_rounded(4.0)
                        .pixels_fit(&px, SurfaceFit::Fill),
                );
            }

            tile = tile.child(
                text(if img.file_name.is_empty() {
                    img.id.as_str()
                } else {
                    img.file_name.as_str()
                })
                .font(theme.ui_font(8.5, 500.0))
                .color(theme.modal_text())
                .truncate(),
            );

            if !img.credit.is_empty() || !img.license.is_empty() {
                tile = tile.child(
                    text(format!("{} {}", img.license, img.credit))
                        .font(theme.ui_font(7.5, 400.0))
                        .color(theme.modal_text_muted())
                        .truncate(),
                );
            } else if !img.factory {
                tile = tile.child(skinned_button(
                    &format!("ld/imgcat/{}", img.id),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(&img.category),
                    None,
                    16.0,
                    7.5,
                    false,
                    move |s| {
                        s.proto.set_layout_image_category(&iid_cat, next_cat);
                    },
                ));
            }

            thumbs = thumbs.child(tile);
        }

        col()
            .w_full()
            .h(150.0)
            .padding(8.0)
            .gap(6.0)
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .child(cat_bar)
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(thumbs),
            )
    } else {
        el()
    };

    (add_bar, img_picker)
}
