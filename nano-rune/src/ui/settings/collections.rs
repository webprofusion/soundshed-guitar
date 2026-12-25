use super::*;
use crate::app_state::{ConfirmAction, PendingPresetAction};
use crate::model_ext::BlendDefinition;

pub(super) fn build_collections_tab(s: &AppState, theme: &Theme) -> El {
    use crate::app_state::{CollectionsSubTab, TonesTab};
    let show_comp = s.client.ext.feature_enabled("compositeEffects");
    let show_blends = s.client.ext.feature_enabled("blendTools");
    let show_layouts = s.client.ext.feature_enabled("effectLayouts");
    let show_wasm = s.client.ext.feature_enabled("customEffects");

    let eff_sub = match s.settings_col_subtab {
        CollectionsSubTab::Composites if show_comp => CollectionsSubTab::Composites,
        CollectionsSubTab::Blends if show_blends => CollectionsSubTab::Blends,
        CollectionsSubTab::Layouts if show_layouts => CollectionsSubTab::Layouts,
        CollectionsSubTab::CustomEffects if show_wasm => CollectionsSubTab::CustomEffects,
        _ => {
            if show_comp {
                CollectionsSubTab::Composites
            } else if show_blends {
                CollectionsSubTab::Blends
            } else if show_layouts {
                CollectionsSubTab::Layouts
            } else {
                CollectionsSubTab::CustomEffects
            }
        }
    };

    let sub_btn = |sub: CollectionsSubTab, lbl: &'static str| {
        skinned_button(
            &format!("set/col-sub/{}", sub.as_usize()),
            theme,
            &s.assets,
            if eff_sub == sub {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(lbl),
            None,
            26.0,
            10.5,
            false,
            move |s| {
                s.settings_col_subtab = sub;

                match sub {
                    CollectionsSubTab::Composites => s.proto.send("requestCompositeLibrary", json!({})),
                    CollectionsSubTab::Layouts => s.proto.request_layout_images(),
                    CollectionsSubTab::CustomEffects => s.proto.send("requestCustomEffectLibrary", json!({})),
                    CollectionsSubTab::Blends => {}
                }
            },
        )
    };

    let library_banner = row()
        .w_full()
        .max_w(1080.0)
        .px(12.0)
        .py(9.0)
        .gap(10.0)
        .center_y()
        .radius(8.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            text(format!(
                "{} {}.",
                tr("library.modelsIrsTheirTagsAnd"),
                tr("library.tonesLibrary")
            ))
            .font(theme.ui_font(11.0, 500.0))
            .color(theme.text_secondary())
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .wrap(),
        )
        .child(skinned_button(
            "set/col-lib",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.openLibrary")),
            None,
            26.0,
            10.5,
            false,
            |s| {
                s.page = Page::Tones;
                s.tones_tab = TonesTab::Library;
            },
        ));

    let mut sub_tabs = row().w_full().gap(6.0).center_y().flex_wrap();

    if show_comp {
        sub_tabs = sub_tabs.child(sub_btn(CollectionsSubTab::Composites, tr("common.compositeEffects")));
    }

    if show_blends {
        sub_tabs = sub_tabs.child(sub_btn(CollectionsSubTab::Blends, tr("library.blends")));
    }

    if show_layouts {
        sub_tabs = sub_tabs.child(sub_btn(CollectionsSubTab::Layouts, tr("common.effectLayouts")));
    }

    if show_wasm {
        sub_tabs = sub_tabs.child(sub_btn(
            CollectionsSubTab::CustomEffects,
            tr("settings.customWasmEffects"),
        ));
    }

    let search_hint = match eff_sub {
        CollectionsSubTab::Composites => tr("library.searchComposites"),
        CollectionsSubTab::Blends => tr("library.searchBlends"),
        CollectionsSubTab::Layouts => tr("library.searchLayouts"),
        CollectionsSubTab::CustomEffects => tr("settings.filterCollections2"),
    };

    let col_q = s.settings_col_search.text.trim().to_lowercase();
    let tools_bar = fit_row(s, "set/col-tools", || {
        row()
            .max_w(1080.0)
            .gap(8.0)
            .center_y()
            .child(
                row()
                    .w(0.0)
                    .grow(1.0)
                    .min_w(120.0)
                    .h(28.0)
                    .px(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.settings_col_search, theme.ui_font(11.0, 500.0))
                            .single_line()
                            .label(search_hint)
                            .placeholder(search_hint, theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.settings_col_search),
                    ),
            )
            .child(skinned_button(
                "set/col-usage",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-refresh"),
                Some(tr("settings.checkUsage")),
                None,
                26.0,
                10.5,
                false,
                |s| {
                    s.client.ext.collection_usage_quiet = false;
                    s.proto.get_collection_usage();
                },
            ))
            .child(if s.client.ext.feature_enabled("resourceCleanup") {
                skinned_button(
                    "set/col-cleanup",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-trash"),
                    Some(tr("settings.removeUnusedResources")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.ask_cleanup_unused_resources();
                    },
                )
            } else {
                el()
            })
    });

    let body = match eff_sub {
        CollectionsSubTab::Composites => composites_list(s, theme, &col_q),
        CollectionsSubTab::Blends => blends_list(s, theme, &col_q),
        CollectionsSubTab::Layouts => collections_layouts::build_layouts_subtab(s, theme, &col_q),
        CollectionsSubTab::CustomEffects => collections_layouts::build_custom_effects_subtab(s, theme, &col_q),
    };

    let namz_bar = if eff_sub == CollectionsSubTab::Blends && s.settings_col_namz_open {
        row()
            .w_full()
            .max_w(1080.0)
            .px(10.0)
            .py(8.0)
            .gap(8.0)
            .center_y()
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.accent())
            .child(text(".NAMZ FILE").font(theme.ui_font(9.5, 700.0)).color(theme.accent()))
            .child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .h(26.0)
                    .px(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.settings_col_namz_path, theme.ui_font(11.0, 500.0))
                            .single_line()
                            .label(tr("settings.pathToNamzBlendArchive"))
                            .placeholder(tr("settings.pastePathToNamzFile"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.settings_col_namz_path)
                            .on_submit(|s: &mut AppState, _tx| {
                                let p = s.settings_col_namz_path.text.trim().trim_matches('"').to_string();

                                if !p.is_empty() {
                                    s.import_blend_archive_path(&p);
                                    s.settings_col_namz_open = false;
                                }
                            }),
                    ),
            )
            .child(skinned_button(
                "set/col-namz-go",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.import2")),
                None,
                26.0,
                10.5,
                s.settings_col_namz_path.text.trim().is_empty(),
                |s| {
                    let p = s.settings_col_namz_path.text.trim().trim_matches('"').to_string();

                    if !p.is_empty() {
                        s.import_blend_archive_path(&p);
                        s.settings_col_namz_open = false;
                    }
                },
            ))
    } else {
        el()
    };

    col()
        .w_full()
        .gap(12.0)
        .child(
            text(tr("settings.collections"))
                .font(theme.title_font(16.0))
                .color(theme.text()),
        )
        .child(library_banner)
        .child(sub_tabs)
        .child(tools_bar)
        .child(namz_bar)
        .child(body)
}

/// One thing in a collection: its name over what it is, and what can be done with it.
pub(super) fn item_row(theme: &Theme, key: String, lead: Option<El>, lines: ItemLines<'_>, actions: Vec<El>) -> El {
    let line = |t: &str, tint: Color| text(t).font(theme.ui_font(10.0, 400.0)).color(tint).w_full().truncate();
    row()
        .key(key)
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(theme.surface())
        .border(1.0, theme.border())
        .children(lead)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(lines.name)
                        .font(theme.ui_font(12.0, 600.0))
                        .color(theme.text())
                        .w_full()
                        .truncate(),
                )
                .child(line(lines.meta, theme.text_muted()))
                .children((!lines.note.is_empty()).then(|| line(lines.note, theme.text_secondary()))),
        )
        .children(actions)
}

pub(super) struct ItemLines<'a> {
    pub name: &'a str,
    pub meta: &'a str,
    pub note: &'a str,
}

pub(super) fn item_button(
    s: &AppState,
    theme: &Theme,
    key: String,
    label: &str,
    tip: &str,
    on: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        &key,
        theme,
        &s.assets,
        ButtonLook::Edged,
        None,
        Some(label),
        None,
        26.0,
        10.5,
        false,
        on,
    )
    .help(tip)
}

/// Delete, off while something uses the item; the tip then says what.
pub(super) fn delete_button(
    s: &AppState,
    theme: &Theme,
    key: String,
    in_use: bool,
    tip: &str,
    on: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        &key,
        theme,
        &s.assets,
        ButtonLook::Danger,
        None,
        Some(tr("common.delete")),
        None,
        26.0,
        10.5,
        in_use,
        on,
    )
    .help(tip)
}

pub(super) fn empty_line(theme: &Theme, message: &str) -> El {
    text(message)
        .font(theme.ui_font(11.5, 400.0))
        .color(theme.text_muted())
        .w_full()
        .wrap()
}

/// Whether anything uses the item, as "blend:<id>", "composite:<id>" or "layout:<id>".
pub(super) fn is_in_use(s: &AppState, key: &str) -> bool {
    s.client.ext.collection_usage.get(key).is_some_and(|(u, _, _)| *u)
}

fn by_name<'a, T>(items: impl Iterator<Item = &'a T>, name_id: impl Fn(&T) -> (&str, &str)) -> Vec<&'a T> {
    let mut out: Vec<&T> = items.collect();
    out.sort_by(|a, b| {
        let ((na, ia), (nb, ib)) = (name_id(a), name_id(b));
        crate::name_order::compare_names(if na.is_empty() { ia } else { na }, if nb.is_empty() { ib } else { nb })
            .then_with(|| ia.cmp(ib))
    });
    out
}

/// Whether any of the texts holds what was typed (already in lower case).
fn found_in<'a>(query: &str, mut texts: impl Iterator<Item = &'a str>) -> bool {
    query.is_empty() || texts.any(|t| t.to_lowercase().contains(query))
}

fn composites_list(s: &AppState, theme: &Theme, query: &str) -> El {
    let all = &s.client.ext.composites;
    let shown = by_name(
        all.iter().filter(|c| {
            let texts = [&c.name, &c.category, &c.description];
            found_in(query, texts.into_iter().chain(&c.tags).map(String::as_str))
        }),
        |c| (&c.name, &c.id),
    );
    let mut list = col().w_full().gap(6.0);

    if all.is_empty() {
        list = list.child(empty_line(theme, tr("library.noCompositeEffectsDefinedYet")));
    } else if shown.is_empty() {
        list = list.child(empty_line(theme, tr("composites.noCompositesMatchYourSearch")));
    }

    for comp in shown {
        let in_use = is_in_use(s, &format!("composite:{}", comp.id));

        let resources = match comp.exposed_resources.len() {
            0 => String::new(),
            count => tr_args("composites.resources", &[("count", &count)]),
        };

        let meta = tr_args(
            "composites.effectsParams",
            &[
                ("inUse", &(if in_use { tr("common.inUse") } else { "" })),
                ("category", &comp.category),
                ("effectCount", &comp.node_count),
                ("count", &comp.exposed_params.len()),
                ("resMeta", &resources),
            ],
        );
        let (edit_id, clone_id, delete_id) = (comp.id.clone(), comp.id.clone(), comp.id.clone());
        let name = comp.name.clone();
        let actions = vec![
            item_button(
                s,
                theme,
                format!("col/cedit/{}", comp.id),
                tr("common.edit"),
                tr("composites.openAsActivePresetTo"),
                move |s| s.request_preset_action(PendingPresetAction::EditComposite(edit_id.clone(), true)),
            ),
            item_button(
                s,
                theme,
                format!("col/cclone/{}", comp.id),
                tr("common.clone"),
                tr("composites.cloneAsNew"),
                move |s| s.request_preset_action(PendingPresetAction::CloneComposite(clone_id.clone())),
            ),
            delete_button(
                s,
                theme,
                format!("col/cdel/{}", comp.id),
                in_use,
                if in_use {
                    tr("composites.inUseRemoveFromPresets")
                } else {
                    tr("common.delete")
                },
                move |s| {
                    s.ask_confirm(
                        tr("composites.deleteComposite"),
                        tr_args("composites.deleteCompositeThisCannotBe", &[("name", &name)]),
                        tr("common.delete"),
                        ConfirmAction::DeleteComposite(delete_id.clone()),
                    );
                },
            ),
        ];
        let lines = ItemLines {
            name: &comp.name,
            meta: &meta,
            note: comp.description.trim(),
        };
        list = list.child(item_row(theme, format!("col/comp/{}", comp.id), None, lines, actions));
    }

    let tools = row()
        .gap(8.0)
        .flex_wrap()
        .child(skinned_button(
            "col/c-new",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.newComposite")),
            None,
            28.0,
            10.5,
            false,
            |s| s.request_preset_action(PendingPresetAction::NewComposite),
        ))
        .child(skinned_button(
            "col/c-from-active",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-save"),
            Some(tr("settings.saveActiveChainAsComposite")),
            None,
            28.0,
            10.5,
            false,
            |s| crate::ui::designers::open_composite_editor_for_active(s, ""),
        ));
    section_card(
        tr_upper("common.compositeEffects"),
        theme,
        col().w_full().gap(10.0).child(tools).child(list),
    )
}

/// How many models a blend plays, each counted once.
fn blend_model_count(b: &BlendDefinition) -> usize {
    let ids: std::collections::HashSet<&str> = b
        .model_mappings
        .iter()
        .map(|m| m.resource_id.as_str())
        .chain(b.models.iter().map(String::as_str))
        .filter(|id| !id.is_empty())
        .collect();
    ids.len()
}

fn blends_list(s: &AppState, theme: &Theme, query: &str) -> El {
    let all = &s.client.ext.blends;
    let shown = by_name(
        all.iter().filter(|b| {
            let texts = [&b.id, &b.name, &b.category, &b.tone_group_id, &b.tone_group_title];
            found_in(query, texts.into_iter().chain(&b.parameters).map(String::as_str))
        }),
        |b| (&b.name, &b.id),
    );
    let mut list = col().w_full().gap(6.0);

    if all.is_empty() {
        list = list.child(empty_line(theme, tr("blends.noBlendsDefinedYet")));
    } else if shown.is_empty() {
        list = list.child(empty_line(theme, tr("blends.noBlendsMatchYourSearch")));
    }

    for b in shown {
        let usage = format!("blend:{}", b.id);
        let in_use = is_in_use(s, &usage);
        let or = |v: &'_ str, other: &'static str| if v.is_empty() { other.to_string() } else { v.to_string() };
        let meta = tr_args(
            "blends.modelsParams",
            &[
                ("factory", &(if b.factory { tr("common.factory2") } else { "" })),
                ("inUse", &(if in_use { tr("common.inUse") } else { "" })),
                ("category", &or(&b.category, "amp")),
                ("modelCount", &blend_model_count(b)),
                ("paramCount", &b.parameters.len()),
                ("mode", &or(&b.mode, "interpolate")),
            ],
        );
        let (edited, exported) = (b.clone(), b.clone());
        let mut actions = vec![
            item_button(
                s,
                theme,
                format!("col/bedit/{}", b.id),
                tr("common.edit"),
                tr("common.edit"),
                move |s| crate::ui::designers::open_blend_editor(s, edited.clone()),
            ),
            item_button(
                s,
                theme,
                format!("col/bexport/{}", b.id),
                tr("common.export"),
                tr("blends.exportAsNamzWithIts"),
                move |s| crate::ui::designers::export_blend(s, &exported),
            ),
        ];

        // A factory blend comes back with its archive, so it offers no Delete.
        if !b.factory {
            let (id, name) = (b.id.clone(), b.name.clone());
            let used_by = s
                .client
                .ext
                .collection_usage
                .get(&usage)
                .map(|(_, _, by)| by.join(", "))
                .filter(|by| in_use && !by.is_empty());
            actions.push(delete_button(
                s,
                theme,
                format!("col/bdel/{}", b.id),
                in_use,
                used_by.as_deref().unwrap_or(tr("common.delete")),
                move |s| {
                    s.ask_confirm(
                        tr("common.deleteBlend"),
                        tr_args("blends.deleteBlendThisCannotBe", &[("original", &name)]),
                        tr("common.delete"),
                        ConfirmAction::DeleteBlend(id.clone()),
                    );
                },
            ));
        }

        let lines = ItemLines {
            name: if b.name.is_empty() { &b.id } else { &b.name },
            meta: &meta,
            note: &b.tone_group_title,
        };
        list = list.child(item_row(theme, format!("col/bl/{}", b.id), None, lines, actions));
    }

    let tools = row()
        .gap(8.0)
        .flex_wrap()
        .child(skinned_button(
            "col/b-new",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("library.newBlend")),
            None,
            28.0,
            10.5,
            false,
            |s| {
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(1, |d| d.as_millis());
                crate::ui::designers::open_blend_editor(
                    s,
                    BlendDefinition {
                        id: format!("blend-{ts}"),
                        name: tr("blends.newBlend").to_string(),
                        category: "amp".to_string(),
                        mode: "interpolate".to_string(),
                        ..Default::default()
                    },
                );
            },
        ))
        .child(
            skinned_button(
                "set/col-namz",
                theme,
                &s.assets,
                if s.settings_col_namz_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(tr("library.importNamz")),
                None,
                28.0,
                10.5,
                false,
                |s| s.settings_col_namz_open = !s.settings_col_namz_open,
            )
            .help(tr("library.importANamzBlendWith")),
        );
    section_card(
        tr_upper("library.blends"),
        theme,
        col().w_full().gap(10.0).child(tools).child(list),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_ext::BlendModelMapping;

    #[test]
    fn a_model_mapped_twice_counts_once() {
        let mapped = |id: &str| BlendModelMapping {
            resource_id: id.into(),
            ..Default::default()
        };
        let b = BlendDefinition {
            models: vec!["a".into(), "c".into()],
            model_mappings: vec![mapped("a"), mapped("b"), mapped("a"), mapped("")],
            ..Default::default()
        };
        assert_eq!(blend_model_count(&b), 3);
    }

    #[test]
    fn items_list_by_name_and_filter_on_every_text() {
        let blend = |id: &str, name: &str| BlendDefinition {
            id: id.into(),
            name: name.into(),
            ..Default::default()
        };
        let all = [
            blend("3", "crunch"),
            blend("2", "Amp 10"),
            blend("1", ""),
            blend("4", "amp 2"),
        ];
        let ids: Vec<&str> = by_name(all.iter(), |b| (&b.name, &b.id))
            .iter()
            .map(|b| b.id.as_str())
            .collect();
        assert_eq!(ids, ["1", "4", "2", "3"]);
        assert!(found_in("gain", ["Amp", "Input Gain"].into_iter()));
        assert!(!found_in("bass", ["Amp", "Input Gain"].into_iter()));
        assert!(found_in("", std::iter::empty()));
    }
}
