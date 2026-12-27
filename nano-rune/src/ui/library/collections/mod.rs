//! What the player has made here: blends, effect layouts, composite effects and custom effects,
//! each a list in place of the models and IRs (`tonesPanel/models/collections.ts`).

mod custom_effects;
mod layouts;

use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use rune::{Color, El, col, el, row, spacer, text, text_input};
use serde_json::json;

use super::model::Source;
use super::{Surface, list};
use crate::app_state::{AppState, ConfirmAction, PendingPresetAction};
use crate::i18n::{tr, tr_args};
use crate::model_ext::BlendDefinition;
use crate::theme::Theme;
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button};

/// A list of what the player has made here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
    Blends,
    Layouts,
    Composites,
    CustomEffects,
}

impl Collection {
    pub const ALL: [Self; 4] = [Self::Blends, Self::Layouts, Self::Composites, Self::CustomEffects];

    /// Its name in the app setting.
    pub fn id(self) -> &'static str {
        match self {
            Self::Blends => "blends",
            Self::Layouts => "layouts",
            Self::Composites => "composites",
            Self::CustomEffects => "customEffects",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Blends => tr("library.blends"),
            Self::Layouts => tr("common.effectLayouts"),
            Self::Composites => tr("common.compositeEffects"),
            Self::CustomEffects => tr("settings.customWasmEffects"),
        }
    }

    /// The feature it needs. Blends are always there.
    pub fn feature(self) -> Option<&'static str> {
        match self {
            Self::Blends => None,
            Self::Layouts => Some("effectLayouts"),
            Self::Composites => Some("compositeEffects"),
            Self::CustomEffects => Some("customEffects"),
        }
    }
}

/// The collections there are: blends always, each of the others with its feature.
pub fn offered(s: &AppState) -> Vec<Collection> {
    Collection::ALL
        .into_iter()
        .filter(|c| c.feature().is_none_or(|f| s.client.ext.feature_enabled(f)))
        .collect()
}

/// The collection in place of the files, while the page is on one that there is.
pub fn shown(s: &AppState, on: Surface) -> Option<Collection> {
    match list(s, on).source {
        Source::Collection(c) if on == Surface::Page && offered(s).contains(&c) => Some(c),
        _ => None,
    }
}

/// Asks the engine for what a collection shows.
pub fn opened(s: &mut AppState, collection: Collection) {
    s.collection_search = crate::text_field::TextEdit::new("");
    s.namz_import_open = false;

    match collection {
        Collection::Composites => s.proto.send("requestCompositeLibrary", json!({})),
        Collection::Layouts => s.proto.request_layout_images(),
        Collection::CustomEffects => s.proto.send("requestCustomEffectLibrary", json!({})),
        Collection::Blends => {}
    }

    s.proto.get_collection_usage();
}

/// A collection's search, its buttons and its list. `places` opens the menu that the rail folds into.
pub fn build(s: &AppState, theme: &Theme, collection: Collection, places: Option<El>) -> El {
    let query = s.collection_search.text.trim().to_lowercase();

    let (tools, items) = match collection {
        Collection::Blends => blends(s, theme, &query),
        Collection::Layouts => layouts::layouts(s, theme, &query),
        Collection::Composites => composites(s, theme, &query),
        Collection::CustomEffects => (el(), custom_effects::custom_effects(s, theme, &query)),
    };

    let search = search_box(s, theme, collection);
    let bar = if s.is_narrow() {
        col()
            .w_full()
            .gap(8.0)
            .child(row().w_full().gap(8.0).center_y().children(places).child(search))
            .child(tools)
    } else {
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .children(places)
            .child(search.max_w(320.0))
            .child(spacer())
            .child(tools)
    };
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(10.0)
        .child(bar)
        .children((collection == Collection::Blends && s.namz_import_open).then(|| namz_bar(s, theme)))
        .child(
            col()
                .key(format!("col/scroll/{}", collection.id()))
                .w_full()
                .grow(1.0)
                .h(0.0)
                .min_h(0.0)
                .scroll_with_bar(theme)
                .child(items.pb(6.0).pr(SCROLL_BAR_W)),
        )
}

fn search_box(s: &AppState, theme: &Theme, collection: Collection) -> El {
    let hint = match collection {
        Collection::Composites => tr("library.searchComposites"),
        Collection::Blends => tr("library.searchBlends"),
        Collection::Layouts => tr("library.searchLayouts"),
        Collection::CustomEffects => tr("settings.filterCollections2"),
    };

    row()
        .w(0.0)
        .grow(1.0)
        .min_w(120.0)
        .h(30.0)
        .px(9.0)
        .gap(7.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .child(icon_el(&s.assets, "ui-search", 13.0, theme.text_muted()))
        .child(
            text_input(&s.collection_search, theme.ui_font(12.0, 400.0))
                .key("col/search")
                .single_line()
                .label(hint)
                .help(hint)
                .placeholder(hint, theme.text_muted())
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.collection_search),
        )
}

fn namz_bar(s: &AppState, theme: &Theme) -> El {
    row()
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(theme.card())
        .border(1.0, theme.accent())
        .child(
            text(".NAMZ FILE")
                .font(theme.ui_font(11.0, 700.0))
                .color(theme.accent()),
        )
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
                    text_input(&s.namz_import_path, theme.ui_font(11.0, 500.0))
                        .single_line()
                        .label(tr("settings.pathToNamzBlendArchive"))
                        .help(tr("settings.pathToNamzBlendArchive"))
                        .placeholder(tr("settings.pastePathToNamzFile"), theme.text_muted())
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.namz_import_path)
                        .on_submit(|s: &mut AppState, _tx| {
                            let p = s.namz_import_path.text.trim().trim_matches('"').to_string();

                            if !p.is_empty() {
                                s.import_blend_archive_path(&p);
                                s.namz_import_open = false;
                            }
                        }),
                ),
        )
        .child(skinned_button(
            "col/namz-go",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.import2")),
            None,
            26.0,
            10.5,
            s.namz_import_path.text.trim().is_empty(),
            |s| {
                let p = s.namz_import_path.text.trim().trim_matches('"').to_string();

                if !p.is_empty() {
                    s.import_blend_archive_path(&p);
                    s.namz_import_open = false;
                }
            },
        ))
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

fn composites(s: &AppState, theme: &Theme, query: &str) -> (El, El) {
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
    (tools, list)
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

fn blends(s: &AppState, theme: &Theme, query: &str) -> (El, El) {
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
                "col/namz",
                theme,
                &s.assets,
                if s.namz_import_open {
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
                |s| s.namz_import_open = !s.namz_import_open,
            )
            .help(tr("library.importANamzBlendWith")),
        );
    (tools, list)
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

    #[test]
    fn blends_are_always_offered_and_the_others_with_their_feature() {
        let mut s = AppState::for_tests();
        assert_eq!(offered(&s), [Collection::Blends]);
        let settings = &mut s.client.ext.app_settings;
        settings.insert("features.effectLayouts.enabled".into(), json!(true));
        settings.insert("features.compositeEffects.enabled".into(), json!(true));
        assert_eq!(
            offered(&s),
            [Collection::Blends, Collection::Layouts, Collection::Composites]
        );

        super::super::set_source(&mut s, Surface::Page, Source::Collection(Collection::Layouts));
        assert_eq!(shown(&s, Surface::Page), Some(Collection::Layouts));

        // Switched off while it is open, the page has the library again.
        let settings = &mut s.client.ext.app_settings;
        settings.insert("features.effectLayouts.enabled".into(), json!(false));
        assert_eq!(shown(&s, Surface::Page), None);
    }
}
