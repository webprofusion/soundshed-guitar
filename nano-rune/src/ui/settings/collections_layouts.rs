use super::*;
use crate::layouts::{EffectLayout, LayoutLibraryEntry as LayoutEntry};
use crate::ui::widgets::icon_el;

pub(super) fn build_layouts_subtab(s: &AppState, theme: &Theme, col_q: &str) -> El {
    let library = &s.client.ext.layout_library;
    let name_of = |e: &LayoutEntry| {
        if e.layout.name.is_empty() {
            tr("layouts.unnamedLayout").to_string()
        } else {
            e.layout.name.clone()
        }
    };
    let mut shown: Vec<(&String, &LayoutEntry)> = library
        .by_effect_type
        .iter()
        .flat_map(|(key, entries)| entries.iter().map(move |e| (key, e)))
        .filter(|(key, e)| {
            [key.as_str(), &e.layout.name, &e.layout.effect_type, &e.layout.author]
                .iter()
                .any(|t| t.to_lowercase().contains(col_q))
        })
        .collect();
    shown.sort_by(|(_, a), (_, b)| {
        crate::name_order::compare_names(&name_of(a), &name_of(b)).then_with(|| a.layout_id.cmp(&b.layout_id))
    });
    let mut list = col().w_full().gap(6.0);

    if shown.is_empty() {
        let message = if library.by_effect_type.values().all(|e| e.is_empty()) {
            tr("layouts.noEffectLayoutsDefinedYet")
        } else {
            tr("layouts.noLayoutsMatchYourSearch")
        };
        list = list.child(collections::empty_line(theme, message));
    }

    for (key, entry) in shown {
        let (layout, name) = (&entry.layout, name_of(entry));
        let id = entry.layout_id.as_str();
        let in_use = collections::is_in_use(s, &format!("layout:{id}"));
        let effect_name = s
            .client
            .find_effect_type(&layout.effect_type)
            .map_or_else(|| layout.effect_type.clone(), |e| e.name.clone());
        let blend_label = if layout.blend_id.is_empty() {
            String::new()
        } else {
            let blend = s.client.ext.blends.iter().find(|b| b.id == layout.blend_id);
            let blend_name = blend.map_or(layout.blend_id.as_str(), |b| b.name.as_str());
            tr_args("common.blend2", &[("blendId", &blend_name)])
        };
        let mut meta = tr_args(
            "layouts.controls",
            &[
                ("effectName", &effect_name),
                ("blendLabel", &blend_label),
                ("controlCount", &layout.controls.len()),
                ("width", &layout.width),
                ("height", &layout.height),
            ],
        );
        let is_default = entry.is_default || library.defaults.get(key).is_some_and(|d| d == id);

        for (shown, label) in [
            (in_use, tr("common.inUse2")),
            (is_default, tr("common.default")),
            (entry.is_factory, tr("common.factory")),
        ] {
            if shown {
                meta.push_str(&format!(" · {label}"));
            }
        }

        let open = |copy: bool| {
            let (et, bid, lid) = (layout.effect_type.clone(), layout.blend_id.clone(), id.to_string());
            let name = layout.name.clone();
            move |s: &mut AppState| {
                if copy {
                    crate::ui::designers::open_layout_copy(s, &et, &bid, &lid);
                } else {
                    crate::ui::designers::open_layout_designer_for(s, &et, &bid, &lid, &name);
                }
            }
        };
        let mut actions = vec![
            collections::item_button(
                s,
                theme,
                format!("col/ledit/{key}/{id}"),
                tr("common.edit"),
                tr("layouts.editInDesigner"),
                open(false),
            ),
            collections::item_button(
                s,
                theme,
                format!("col/ldup/{key}/{id}"),
                tr("common.duplicate"),
                tr("layouts.startANewLayoutFrom"),
                open(true),
            ),
        ];

        if !entry.is_factory {
            let action = crate::app_state::ConfirmAction::DeleteLayout(
                layout.effect_type.clone(),
                id.to_string(),
                layout.blend_id.clone(),
            );
            let name = name.clone();
            actions.push(collections::delete_button(
                s,
                theme,
                format!("col/ldel/{key}/{id}"),
                in_use,
                if in_use {
                    tr("layouts.inUseRemoveLayoutRules")
                } else {
                    tr("layouts.deleteLayout")
                },
                move |s| {
                    s.ask_confirm(
                        tr("common.deleteLayout"),
                        tr_args("common.deleteLayout2", &[("name", &name)]),
                        tr("common.delete"),
                        action.clone(),
                    );
                },
            ));
        }

        let author = if layout.author.is_empty() {
            String::new()
        } else {
            tr_args("common.by", &[("author", &layout.author)])
        };
        let lines = collections::ItemLines {
            name: &name,
            meta: &meta,
            note: &author,
        };
        list = list.child(collections::item_row(
            theme,
            format!("col/lay/{key}/{id}"),
            Some(thumbnail(s, theme, layout)),
            lines,
            actions,
        ));
    }

    section_card(
        tr_upper("common.effectLayouts"),
        theme,
        col()
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .gap(8.0)
                    .child(skinned_button(
                        "col/l-new",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-plus"),
                        Some(tr("settings.designNewLayout")),
                        None,
                        26.0,
                        10.5,
                        false,
                        |s| {
                            let (et, bid) = s
                                .client
                                .active_preset
                                .as_ref()
                                .and_then(|p| p.graph.find_node(&s.selected_node_id))
                                .map(|n| {
                                    (
                                        n.node_type.clone(),
                                        n.config.get("blendId").cloned().unwrap_or_default(),
                                    )
                                })
                                .unwrap_or_else(|| (crate::model::GUID_PARAMETRIC_EQ.to_string(), String::new()));
                            crate::ui::designers::open_layout_designer_for(s, &et, &bid, "", "");
                        },
                    ))
                    .child(skinned_button(
                        "col/l-imp",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-folder"),
                        Some(tr("settings.importLayout")),
                        None,
                        26.0,
                        10.5,
                        false,
                        |s| {
                            s.proto.import_effect_layout("import-col-layout");
                        },
                    )),
            )
            .child(list),
    )
}

fn thumbnail(s: &AppState, theme: &Theme, layout: &EffectLayout) -> El {
    let picture = layout
        .backgrounds
        .iter()
        .find(|b| b.bg_type == "image" && !b.value.is_empty())
        .and_then(|b| s.proto.resolve_layout_image(&b.value))
        .and_then(|abs| s.assets.image_abs_sized(&abs, 96.0));
    let frame = el()
        .size(44.0, 28.0)
        .min_w(44.0)
        .radius(4.0)
        .border(1.0, theme.border());

    match picture {
        Some(px) => frame.clip_rounded(4.0).pixels_fit(&px, rune::SurfaceFit::Fill),
        None => frame
            .center()
            .fill(theme.elevated())
            .child(icon_el(&s.assets, "ui-effect", 14.0, theme.text_muted())),
    }
}

pub(super) fn build_custom_effects_subtab(s: &AppState, theme: &Theme, col_q: &str) -> El {
    let mut list = col().w_full().gap(6.0);
    let mut shown_wasm = 0usize;

    for ce in &s.client.ext.custom_effects {
        if !col_q.is_empty() && !ce.name.to_lowercase().contains(col_q) && !ce.category.to_lowercase().contains(col_q) {
            continue;
        }

        shown_wasm += 1;

        let id_del = ce.id.clone();
        list = list.child(
            row()
                .key(format!("col/wasm/{}", ce.id))
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(ce.name.as_str())
                                .font(theme.ui_font(12.0, 600.0))
                                .color(theme.text())
                                .truncate(),
                        )
                        .child(
                            text(format!("{} · {}", ce.category, ce.description))
                                .font(theme.ui_font(10.0, 400.0))
                                .color(theme.text_muted())
                                .truncate(),
                        ),
                )
                .child({
                    let cname = ce.name.clone();
                    skinned_button(
                        &format!("col/wdel/{}", ce.id),
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        None,
                        Some(24.0),
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("settings.deleteCustomWasmEffect"),
                                tr_args("settings.deleteCustomEffectThisCannot", &[("cname", &cname)]),
                                tr("common.delete"),
                                crate::app_state::ConfirmAction::DeleteCustomEffect(id_del.clone()),
                            );
                        },
                    )
                }),
        );
    }

    if shown_wasm == 0 {
        list = list.child(
            text(if s.client.ext.custom_effects.is_empty() {
                tr("settings.noCustomWasmEffectsSaved")
            } else {
                tr("app.noMatchWasFound")
            })
            .font(theme.ui_font(11.5, 400.0))
            .color(theme.text_muted()),
        );
    }

    section_card(tr_upper("settings.customWasmEffects"), theme, list)
}
