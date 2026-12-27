//! The bar over the ticked rows, and its two dialogs: Tags… and Set category…
//! (`models/bulk.ts`, `resourceBrowser/bulkTagModal.ts`).

use crate::ui::scroll_bar::ScrollBar;
use rune::{Cursor, El, col, el, row, spacer, text, text_input};
use serde_json::{Value, json};

use super::chrome::{Ink, Menu, anchor_of, anchored, dialog, dialog_buttons, icon_button, link};
use super::edit::add_typed;
use super::model::{count_tags, describe_rows};
use super::row::{LibRow, norm_path};
use super::suggest::{Subject, suggest_for_many};
use super::{Surface, actions, chosen_rows, identify, kind_counts, known_tags, listing};
use crate::app_state::{AppState, OpenForm};
use crate::i18n::{tr, tr_args};
use crate::text_field::TextEdit;
use crate::theme::Theme;
use crate::ui::fit_row::fit_row;
use crate::ui::widgets::{ButtonLook, icon_el, segmented, skinned_button, tag_pill_input};

#[derive(Clone, Debug)]
pub enum BulkDialog {
    Tags {
        rows: Vec<LibRow>,
        /// What they carry, how many of them, and whether it is to be taken off.
        current: Vec<(String, usize, bool)>,
        add: Vec<String>,
        new_tag: TextEdit,
        known: Vec<String>,
        suggested: Vec<String>,
    },
    Category {
        rows: Vec<LibRow>,
        category: TextEdit,
        choices: Vec<String>,
        /// All of them are IRs, which are cabs or reverbs and nothing else.
        irs_only: bool,
        mixed: bool,
    },
}

/// "3 models", or the one row's name.
fn subject(rows: &[LibRow]) -> String {
    if rows.len() == 1 {
        rows[0].name.clone()
    } else {
        describe_rows(rows)
    }
}

pub fn open_tags(s: &mut AppState, rows: Vec<LibRow>) {
    let mut current = count_tags(rows.iter().map(|r| r.tags.as_slice()));
    current.sort_by(|a, b| crate::name_order::compare_names(&a.0, &b.0));
    let known: Vec<String> = known_tags(s, None).into_iter().map(|t| t.0).collect();
    let subjects: Vec<Subject> = rows
        .iter()
        .map(|r| Subject {
            gear: String::new(),
            tone_type: String::new(),
            folder: r.file_path.rsplit(['/', '\\']).nth(1).unwrap_or("").to_string(),
            ..Subject::of(r)
        })
        .collect();
    s.lib_ui.bulk = Some(BulkDialog::Tags {
        suggested: suggest_for_many(&subjects, &known, 6),
        rows,
        current: current.into_iter().map(|(t, n)| (t, n, false)).collect(),
        add: Vec::new(),
        new_tag: TextEdit::new(""),
        known,
    });
    s.form_filled(OpenForm::LibraryBulk);
}

fn open_category(s: &mut AppState, rows: Vec<LibRow>) {
    let irs = rows.iter().filter(|r| r.resource_type == "ir").count();
    let mut choices: Vec<String> = Vec::new();

    for (kind, category, _) in kind_counts(s) {
        if kind == "nam" && !category.is_empty() && !choices.iter().any(|c| c.eq_ignore_ascii_case(&category)) {
            choices.push(category);
        }
    }

    choices.sort_by(|a, b| crate::name_order::compare_names(a, b));
    let irs_only = irs == rows.len();
    s.lib_ui.bulk = Some(BulkDialog::Category {
        category: TextEdit::new(if irs_only { "cab" } else { "" }),
        mixed: irs > 0 && !irs_only,
        irs_only,
        rows,
        choices,
    });
    s.pending_focus_key = Some("lib-cat/input".to_string());
    s.form_filled(OpenForm::LibraryBulk);
}

/// What was chosen or typed in the open dialog, as text to compare.
pub fn typed(s: &AppState) -> String {
    match &s.lib_ui.bulk {
        Some(BulkDialog::Tags {
            current, add, new_tag, ..
        }) => format!("{current:?} {add:?} {}", new_tag.text.trim()),
        Some(BulkDialog::Category { category, .. }) => category.text.trim().to_string(),
        None => String::new(),
    }
}

/// The rows the open dialog changes, by name or number.
pub fn open_subject(s: &AppState) -> String {
    match &s.lib_ui.bulk {
        Some(BulkDialog::Tags { rows, .. } | BulkDialog::Category { rows, .. }) => subject(rows),
        None => String::new(),
    }
}

pub fn apply(s: &mut AppState) {
    match &s.lib_ui.bulk {
        Some(BulkDialog::Tags { .. }) => apply_tags(s),
        Some(BulkDialog::Category { .. }) => apply_category(s),
        None => {}
    }
}

fn apply_tags(s: &mut AppState) {
    let Some(BulkDialog::Tags {
        rows,
        current,
        mut add,
        new_tag,
        ..
    }) = s.lib_ui.bulk.take()
    else {
        return;
    };
    let remove: Vec<String> = current.into_iter().filter(|c| c.2).map(|c| c.0).collect();
    add_typed(&mut add, &new_tag.text);
    add.retain(|t| !remove.iter().any(|r| r.eq_ignore_ascii_case(t)));

    if add.is_empty() && remove.is_empty() {
        return;
    }

    let (entries, files): (Vec<&LibRow>, Vec<&LibRow>) = rows.iter().partition(|r| !r.library_id.is_empty());
    let library: Vec<(String, String)> = entries
        .iter()
        .map(|r| (r.resource_type.clone(), r.library_id.clone()))
        .collect();
    let index: Vec<(String, String, String)> = files
        .iter()
        .map(|r| (r.index_entry_id.clone(), r.file_path.clone(), r.resource_type.clone()))
        .collect();
    s.proto.batch_update_row_tags(&library, &index, &add, &remove);
    let paths: Vec<String> = files.iter().map(|r| norm_path(&r.file_path)).collect();
    let idx = &mut s.client.ext.local_index;

    for f in idx.items.iter_mut().chain(&mut idx.listing.files) {
        if paths.contains(&norm_path(&f.path)) {
            f.tags.retain(|t| !remove.iter().any(|r| r.eq_ignore_ascii_case(t)));
            add_typed(&mut f.tags, &add.join(","));
            f.metadata = f.metadata.to_vec().into();
        }
    }

    let quoted = |tags: &[String]| tags.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(", ");
    let mut parts = Vec::new();

    if !add.is_empty() {
        parts.push(tr_args("library.added", &[("tag", &quoted(&add))]));
    }

    if !remove.is_empty() {
        parts.push(format!("{} {}", tr("library.removed"), quoted(&remove)));
    }

    s.client.set_toast(tr_args(
        "library.on2",
        &[("parts", &parts.join("; ")), ("count", &subject(&rows))],
    ));
}

/// One `batchUpdateLibraryResources` with the category of every entry.
fn category_request(rows: &[LibRow], category: &str) -> Value {
    let updates: Vec<Value> = rows
        .iter()
        .map(|r| json!({ "resourceType": r.resource_type, "resourceId": r.library_id, "category": category }))
        .collect();
    json!({ "updates": updates })
}

fn apply_category(s: &mut AppState) {
    let Some(BulkDialog::Category { rows, category, .. }) = s.lib_ui.bulk.take() else {
        return;
    };
    let category = category.text.trim();

    if category.is_empty() {
        return;
    }

    s.proto
        .send("batchUpdateLibraryResources", category_request(&rows, category));
    s.client.set_toast(tr_args(
        "library.movedTo",
        &[("entries", &describe_rows(&rows)), ("category", &category)],
    ));
}

/// A tag that is offered: a press adds it.
pub fn offer_chip(theme: &Theme, key: &str, tag: &str, add: impl Fn(&mut AppState) + 'static) -> El {
    row()
        .key(format!("{key}/{tag}"))
        .role("button")
        .focusable(true)
        .h(24.0)
        .px(8.0)
        .center()
        .radius(10.0)
        .border(1.0, theme.modal_border())
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .help(tr_args("library.addTheTag", &[("tag", &tag)]))
        .on_press(move |s: &mut AppState| add(s))
        .child(
            text(format!("+ {tag}"))
                .font(theme.ui_font(10.5, 500.0))
                .color(theme.modal_text_secondary()),
        )
}

pub fn build(s: &AppState, theme: &Theme) -> Option<El> {
    let shut = |s: &mut AppState| s.close_form(OpenForm::LibraryBulk);
    let quiet = |t: &str| {
        text(t)
            .font(theme.ui_font(11.5, 400.0))
            .color(theme.modal_text_muted())
            .wrap()
    };

    match s.lib_ui.bulk.as_ref()? {
        BulkDialog::Tags {
            rows,
            current,
            add,
            new_tag,
            known,
            suggested,
        } => {
            let mut pills = row().w_full().gap(5.0).flex_wrap();

            for (i, (tag, count, off)) in current.iter().enumerate() {
                let partial = *count < rows.len();
                let ink = if *off { theme.modal_text_muted() } else { theme.accent() };
                pills = pills.child(
                    row()
                        .key(format!("lib-tags/has/{tag}"))
                        .role("button")
                        .focusable(true)
                        .h(24.0)
                        .px(8.0)
                        .gap(5.0)
                        .center_y()
                        .radius(11.0)
                        .fill(if *off || partial {
                            rune::Color::TRANSPARENT
                        } else {
                            theme.accent_tint()
                        })
                        .border(1.0, if *off { theme.modal_border() } else { theme.accent() })
                        .opacity(if *off {
                            0.55
                        } else if partial {
                            0.8
                        } else {
                            1.0
                        })
                        .cursor(Cursor::Pointer)
                        .help(if partial {
                            tr_args("library.onOfClickToTake", &[("count", count), ("total", &rows.len())])
                        } else {
                            tr("library.onAllOfThemClick").to_string()
                        })
                        .on_press(move |s: &mut AppState| {
                            if let Some(BulkDialog::Tags { current, .. }) = &mut s.lib_ui.bulk
                                && let Some(c) = current.get_mut(i)
                            {
                                c.2 = !c.2;
                            }
                        })
                        .child(text(tag).font(theme.ui_font(10.5, 600.0)).color(ink))
                        .child(icon_el(&s.assets, if *off { "ui-undo" } else { "ui-close" }, 8.0, ink)),
                );
            }

            let mut offers = row().w_full().gap(5.0).flex_wrap();
            let left: Vec<&String> = suggested
                .iter()
                .filter(|t| !add.iter().any(|a| a.eq_ignore_ascii_case(t)))
                .collect();

            for tag in &left {
                let picked = (*tag).clone();
                offers = offers.child(offer_chip(theme, "lib-tags/offer", tag, move |s| {
                    if let Some(BulkDialog::Tags { add, .. }) = &mut s.lib_ui.bulk {
                        add_typed(add, &picked);
                    }
                }));
            }

            let body = col()
                .w_full()
                .px(18.0)
                .py(14.0)
                .gap(10.0)
                .child(if current.is_empty() {
                    quiet(tr("library.noTagsYet"))
                } else {
                    pills
                })
                .child(quiet(tr("library.addToAllOfThem")))
                .child(tag_pill_input(
                    "lib-tags/add",
                    theme,
                    &s.assets,
                    add,
                    if new_tag.text.trim().is_empty() { &[] } else { known },
                    new_tag,
                    tr("library.typeOrPickTags"),
                    |s| match &mut s.lib_ui.bulk {
                        Some(BulkDialog::Tags { new_tag, .. }) => new_tag,
                        _ => &mut s.lib_ui.tag_find,
                    },
                    |s, tag| {
                        if let Some(BulkDialog::Tags { add, new_tag, .. }) = &mut s.lib_ui.bulk {
                            add_typed(add, &tag);
                            *new_tag = TextEdit::new("");
                        }
                    },
                    |s, tag| {
                        if let Some(BulkDialog::Tags { add, .. }) = &mut s.lib_ui.bulk {
                            add.retain(|t| *t != tag);
                        }
                    },
                ))
                .children((!left.is_empty()).then_some(offers));
            let foot = dialog_buttons(s, theme, "lib-tags", tr("common.apply"), false, shut, apply_tags);
            Some(dialog(
                s,
                theme,
                "lib-tags",
                460.0,
                tr("common.tags"),
                &tr_args("library.on", &[("subject", &subject(rows))]),
                col()
                    .w_full()
                    .max_h((s.viewport[1] - 160.0).max(120.0))
                    .key("lib-tags/scroll")
                    .scroll_with_bar(theme)
                    .child(body),
                foot,
                shut,
            ))
        }
        BulkDialog::Category {
            rows,
            category,
            choices,
            irs_only,
            mixed,
        } => {
            let field = if *irs_only {
                let labels = [tr("library.cabs").to_string(), tr("library.reverbs").to_string()];
                segmented(
                    "lib-cat/ir",
                    theme,
                    &labels,
                    Some(usize::from(category.text == "reverb")),
                    28.0,
                    |s, i| set_category(s, if i == 1 { "reverb" } else { "cab" }),
                )
            } else {
                let names = choices.clone();
                row()
                    .w_full()
                    .gap(4.0)
                    .center_y()
                    .child(
                        row()
                            .grow(1.0)
                            .w(0.0)
                            .min_w(0.0)
                            .h(30.0)
                            .px(9.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.modal_border())
                            .child(
                                text_input(category, theme.ui_font(12.0, 400.0))
                                    .key("lib-cat/input")
                                    .single_line()
                                    .label(tr("common.category"))
                                    .help(tr("common.category"))
                                    .placeholder(tr("library.chooseOrTypeACategory"), theme.modal_text_muted())
                                    .color(theme.modal_text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| match &mut s.lib_ui.bulk {
                                        Some(BulkDialog::Category { category, .. }) => category,
                                        _ => &mut s.lib_ui.tag_find,
                                    })
                                    .on_submit(|s: &mut AppState, _tx| apply_category(s)),
                            ),
                    )
                    .child(anchored(
                        icon_button(
                            s,
                            "lib-cat/list",
                            "ui-chevron-down",
                            10.0,
                            theme.modal_text_muted(),
                            Ink::dialog(theme).hover(),
                            tr("common.category"),
                            move |s| {
                                let mut m = Menu::default();

                                for name in &names {
                                    let pick = name.clone();
                                    m.item(name.clone(), move |s| set_category(s, &pick));
                                }

                                let at = anchor_of(s, "lib-cat/list");
                                m.open(s, "lib-cat/list", at);
                            },
                        ),
                        "lib-cat/list",
                    ))
            };
            let body = col()
                .w_full()
                .px(18.0)
                .py(14.0)
                .gap(10.0)
                .child(quiet(&tr_args(
                    "library.setTheCategoryOf",
                    &[("entries", &describe_rows(rows))],
                )))
                .child(field)
                .children(mixed.then(|| quiet(tr("library.anIrIsACab"))));
            let foot = dialog_buttons(
                s,
                theme,
                "lib-cat",
                tr("common.apply"),
                category.text.trim().is_empty(),
                shut,
                apply_category,
            );
            Some(dialog(
                s,
                theme,
                "lib-cat",
                420.0,
                tr("common.setCategory"),
                "",
                body,
                foot,
                shut,
            ))
        }
    }
}

fn set_category(s: &mut AppState, to: &str) {
    if let Some(BulkDialog::Category { category, .. }) = &mut s.lib_ui.bulk {
        *category = TextEdit::new(to);
    }
}

/// What can be done to the ticked rows, under the list.
pub fn build_bar(s: &AppState, theme: &Theme) -> Option<El> {
    let chosen = chosen_rows(s);

    if chosen.is_empty() {
        return None;
    }

    let on = Surface::Page;
    let all = listing(s, on);
    let listed: Vec<String> = all
        .listed_rows()
        .filter(|r| r.origin_is_library || r.is_available())
        .map(|r| r.key.clone())
        .collect();
    let entries: Vec<LibRow> = chosen
        .iter()
        .filter(|r| r.origin_is_library && !r.built_in)
        .cloned()
        .collect();
    let to_add = chosen
        .iter()
        .filter(|r| !r.origin_is_library && !r.in_library && r.is_available())
        .count();
    let models = actions::blendable(&chosen);
    let files: Vec<LibRow> = chosen.iter().filter(|r| identify::is_wanted(s, r)).cloned().collect();
    let button =
        |key: &str, icon: Option<&str>, label: &str, look: ButtonLook, off: bool, act: Box<dyn Fn(&mut AppState)>| {
            let help = match key {
                "tags" => tr("library.addOrRemoveTagsOn"),
                "fav" if to_add > 0 => tr("library.filesThatAreNotIn"),
                "identify" => tr("library.looksEachFileUpOn"),
                _ => "",
            };

            let node = skinned_button(
                &format!("tlib/bulk/{key}"),
                theme,
                &s.assets,
                look,
                icon,
                Some(label),
                None,
                26.0,
                11.0,
                off,
                act,
            );

            if help.is_empty() { node } else { node.help(help) }
        };
    let bar = fit_row(s, "tlib/bulk", || {
        let mut bar = row().w_full().gap(6.0).center_y().child(
            text(tr_args("library.selected3", &[("selected", &chosen.len())]))
                .font(theme.ui_font(11.5, 600.0))
                .color(theme.text()),
        );

        if chosen.len() < listed.len() {
            let keys = listed.clone();
            bar = bar.child(link(
                theme,
                "tlib/bulk/all",
                &tr_args("library.selectAll", &[("listed", &listed.len())]),
                11.0,
                "",
                move |s| s.tones_lib_selected.extend(keys.iter().cloned()),
            ));
        }

        bar = bar.child(spacer());
        // What comes with the app has no Edit.
        let rows: Vec<LibRow> = chosen.iter().filter(|r| !r.built_in).cloned().collect();

        if !rows.is_empty() {
            bar = bar.child(button(
                "tags",
                None,
                tr("library.tags"),
                ButtonLook::Edged,
                false,
                Box::new(move |s| open_tags(s, rows.clone())),
            ));
        }

        if !entries.is_empty() {
            let rows = entries.clone();
            bar = bar.child(button(
                "category",
                None,
                tr("library.setCategory"),
                ButtonLook::Edged,
                false,
                Box::new(move |s| open_category(s, rows.clone())),
            ));
        }

        let rows = chosen.clone();
        bar = bar.child(button(
            "fav",
            Some("ui-heart"),
            tr("common.favourite"),
            ButtonLook::Edged,
            false,
            Box::new(move |s| actions::favourite_rows(s, &rows)),
        ));

        if to_add > 0 {
            let rows = chosen.clone();
            bar = bar.child(button(
                "add",
                Some("ui-plus"),
                &tr_args("library.addToLibrary3", &[("toAdd", &to_add)]),
                ButtonLook::Edged,
                false,
                Box::new(move |s| {
                    actions::add_to_library(s, &rows, false, false);
                }),
            ));
        }

        if !files.is_empty() {
            let (rows, n) = (files.clone(), files.len());
            let label = if n > identify::BATCH {
                tr_args(
                    "library.identifyOnTone3000Of",
                    &[("identifyBatch", &identify::BATCH), ("toIdentify", &n)],
                )
            } else {
                tr_args("library.identifyOnTone30002", &[("count", &n)])
            };
            bar = bar.child(button(
                "identify",
                None,
                &label,
                ButtonLook::Edged,
                s.lib_ui.identify.is_running(),
                Box::new(move |s| identify::start(s, rows.clone(), true)),
            ));
        }

        if models.len() >= 2 {
            let ids = models.clone();
            bar = bar.child(button(
                "blend",
                None,
                tr("common.createBlend"),
                ButtonLook::Edged,
                false,
                Box::new(move |s| {
                    let title = tr_args("library.selected2", &[("count", &ids.len())]);
                    actions::create_blend(s, &title, "", ids.clone());
                }),
            ));
        }

        if !entries.is_empty() {
            let rows = entries.clone();
            bar = bar.child(button(
                "delete",
                Some("ui-trash"),
                tr("common.delete3"),
                ButtonLook::Danger,
                false,
                Box::new(move |s| actions::ask_delete(s, &rows)),
            ));
        }

        bar.child(button(
            "clear",
            Some("ui-close"),
            tr("common.clear"),
            ButtonLook::Tool,
            false,
            Box::new(|s| s.tones_lib_selected.clear()),
        ))
    });
    Some(
        el().key("tlib/bulk-bar")
            .w_full()
            .px(10.0)
            .py(7.0)
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.accent())
            .child(bar),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_category_is_all_that_is_sent() {
        let row = LibRow {
            resource_type: "nam".into(),
            library_id: "a".into(),
            name: "Plexi".into(),
            ..Default::default()
        };
        assert_eq!(
            category_request(&[row], "pedal"),
            json!({ "updates": [{ "resourceType": "nam", "resourceId": "a", "category": "pedal" }] })
        );
    }
}
