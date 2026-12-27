//! "Manage tags…": every tag of the library and the folders, with filtering, renaming, merging
//! and deleting (`resourceBrowser/tagManagerModal.ts`).

use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use rune::{El, col, el, row, spacer, text, text_input};
use serde_json::json;

use super::actions::{LibraryAction, confirm};
use super::chrome::{Ink, dialog};
use super::model::{grouped, same_text};
use super::{Surface, known_tags, list, only_type, set_filter};
use crate::app_state::{AppState, ConfirmAction};
use crate::i18n::{tr, tr_args};
use crate::text_field::TextEdit;
use crate::theme::Theme;
use crate::ui::widgets::{ButtonLook, icon_el, segmented, skinned_button};

#[derive(Clone, Debug, Default)]
pub struct TagManager {
    pub on: Surface,
    pub search: TextEdit,
    pub by_count: bool,
}

pub fn open(s: &mut AppState, on: Surface) {
    s.lib_ui.popover = None;
    s.lib_ui.tag_manager = Some(TagManager {
        on,
        ..Default::default()
    });
}

/// Renames a tag everywhere it can be, and in the lists filtered by it.
pub fn rename(s: &mut AppState, old: &str, new: &str) {
    s.proto.send(
        "batchUpdateLibraryResources",
        json!({ "renameTag": { "from": old, "to": new }, "syncLocalIndex": true }),
    );
    refilter(s, old, Some(new));
}

pub fn delete(s: &mut AppState, tag: &str) {
    s.proto.send(
        "batchUpdateLibraryResources",
        json!({ "deleteTag": tag, "syncLocalIndex": true }),
    );
    refilter(s, tag, None);
}

fn refilter(s: &mut AppState, old: &str, new: Option<&str>) {
    for on in [Surface::Page, Surface::Picker] {
        if !list(s, on).filter.has_tag(old) {
            continue;
        }

        set_filter(s, on, |f| {
            f.tags.retain(|t| !same_text(t, old));

            if let Some(new) = new
                && !f.has_tag(new)
            {
                f.tags.push(new.to_string());
            }
        });
    }
}

/// Spellings of what looks like one tag: the most used, which the others would become.
#[derive(Debug, PartialEq)]
struct Similar {
    target: String,
    all: Vec<(String, usize)>,
    others: Vec<String>,
}

fn similar_tags(tags: &[(String, usize)], built_in: impl Fn(&str) -> bool) -> Vec<Similar> {
    let mut groups: Vec<(String, Vec<(String, usize)>)> = Vec::new();

    for tag in tags {
        let slug: String = tag
            .0
            .to_lowercase()
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();

        if slug.len() < 2 {
            continue;
        }

        match groups.iter_mut().find(|g| g.0 == slug) {
            Some(g) => g.1.push(tag.clone()),
            None => groups.push((slug, vec![tag.clone()])),
        }
    }

    groups
        .into_iter()
        .filter(|g| g.1.len() > 1)
        .filter_map(|(_, mut all)| {
            all.sort_by_key(|t| std::cmp::Reverse(t.1));
            let others: Vec<String> = all[1..].iter().map(|t| t.0.clone()).filter(|t| !built_in(t)).collect();
            (!others.is_empty()).then(|| Similar {
                target: all[0].0.clone(),
                all,
                others,
            })
        })
        .collect()
}

/// The tags entries that came with the app carry, which cannot be changed.
fn built_in_tags(s: &AppState) -> Vec<String> {
    s.client
        .resources
        .values()
        .flatten()
        .filter(|r| r.origin == "built-in")
        .flat_map(|r| r.tags.iter().map(|t| t.trim().to_lowercase()))
        .collect()
}

pub fn build(s: &AppState, theme: &Theme) -> Option<El> {
    let m = s.lib_ui.tag_manager.as_ref()?;
    let on = m.on;
    let all = known_tags(s, only_type(s, on));
    let fixed = built_in_tags(s);
    let is_fixed = |tag: &str| fixed.contains(&tag.trim().to_lowercase());
    let active = &list(s, on).filter;
    let find = m.search.text.trim().to_lowercase();
    let mut tags: Vec<&(String, usize)> = all
        .iter()
        .filter(|t| find.is_empty() || t.0.to_lowercase().contains(&find))
        .collect();

    if m.by_count {
        tags.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| crate::name_order::compare_names(&a.0, &b.0)));
    }

    let quiet = |t: &str| text(t).font(theme.ui_font(11.0, 400.0)).color(theme.modal_text_muted());
    let sorts = [tr("common.nameAZ").to_string(), tr("library.mostUsed").to_string()];
    let tools = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .h(28.0)
                .px(9.0)
                .gap(7.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(icon_el(&s.assets, "ui-search", 12.0, theme.modal_text_muted()))
                .child(
                    text_input(&m.search, theme.ui_font(12.0, 400.0))
                        .key("lib-tagman/search")
                        .single_line()
                        .label(tr("library.searchTags"))
                        .help(tr("library.searchTags"))
                        .placeholder(tr("library.searchTags"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut manager(s).search),
                ),
        )
        .child(segmented(
            "lib-tagman/sort",
            theme,
            &sorts,
            Some(usize::from(m.by_count)),
            28.0,
            |s, i| manager(s).by_count = i == 1,
        ))
        .children((!all.is_empty()).then(|| {
            skinned_button(
                "lib-tagman/clear",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("library.clearFilters")),
                None,
                28.0,
                11.0,
                active.tags.is_empty(),
                move |s| set_filter(s, on, |f| f.tags.clear()),
            )
        }));
    let mut similar = col().w_full().gap(5.0);
    let groups = similar_tags(&all, is_fixed);

    if !groups.is_empty() {
        similar = similar.child(
            text(tr_args("library.similarTagsDetected", &[("count", &groups.len())]))
                .font(theme.ui_font(11.0, 600.0))
                .color(theme.modal_text_secondary()),
        );
    }

    for (i, g) in groups.iter().take(4).enumerate() {
        let names = g
            .all
            .iter()
            .map(|(t, n)| format!("\"{t}\" ({n})"))
            .collect::<Vec<_>>()
            .join(" · ");
        let (sources, target) = (g.others.clone(), g.target.clone());
        similar = similar.child(
            row()
                .w_full()
                .px(10.0)
                .py(5.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .child(quiet(&names).grow(1.0).w(0.0).min_w(0.0).truncate())
                .child(skinned_button(
                    &format!("lib-tagman/merge/{i}"),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(&tr_args("library.mergeInto2", &[("tag", &g.target)])),
                    None,
                    24.0,
                    10.5,
                    false,
                    move |s| {
                        let quoted: Vec<String> = sources.iter().map(|t| format!("\"{t}\"")).collect();
                        confirm(
                            s,
                            tr("library.mergeSimilarTags"),
                            tr_args(
                                "library.mergeInto",
                                &[("sources", &quoted.join(", ")), ("targetTag", &target)],
                            ),
                            tr("common.merge"),
                            LibraryAction::MergeTags(sources.clone(), target.clone()),
                        );
                    },
                )),
        );
    }

    let mut rows = col().w_full().gap(1.0);

    for (tag, count) in &tags {
        let (picked, fixed) = (active.has_tag(tag), is_fixed(tag));
        let (toggle, old, gone) = (tag.clone(), tag.clone(), tag.clone());
        let n = *count;
        rows = rows.child(
            row()
                .w_full()
                .h(32.0)
                .px(6.0)
                .gap(8.0)
                .center_y()
                .radius(5.0)
                .hover_fill(Ink::dialog(theme).hover())
                .child(
                    row()
                        .key(format!("lib-tagman/tag/{tag}"))
                        .role("button")
                        .focusable(true)
                        .grow(1.0)
                        .w(0.0)
                        .min_w(0.0)
                        .h_full()
                        .gap(8.0)
                        .center_y()
                        .cursor(rune::Cursor::Pointer)
                        .help(if picked {
                            tr("library.removeTagFilter")
                        } else {
                            tr("library.filterByThisTag")
                        })
                        .on_press(move |s: &mut AppState| set_filter(s, on, |f| f.toggle_tag(&toggle)))
                        .child(el().w(12.0).child(if picked {
                            icon_el(&s.assets, "ui-check", 11.0, theme.accent())
                        } else {
                            el()
                        }))
                        .child(
                            text(tag)
                                .font(theme.ui_font(12.0, if picked { 600.0 } else { 400.0 }))
                                .color(if picked { theme.accent() } else { theme.modal_text() })
                                .truncate(),
                        )
                        .child(quiet(&grouped(*count)))
                        .children(fixed.then(|| {
                            el().px(6.0)
                                .py(1.0)
                                .radius(4.0)
                                .border(1.0, theme.modal_border())
                                .child(quiet(tr("library.builtIn")).font(theme.ui_font(11.0, 500.0)))
                        })),
                )
                .child(
                    skinned_button(
                        &format!("lib-tagman/rename/{tag}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(tr("library.renameMerge")),
                        None,
                        24.0,
                        10.5,
                        fixed,
                        move |s| {
                            s.ask_prompt(
                                tr("library.renameOrMergeTag"),
                                tr_args("library.renameEnteringAnExistingTag", &[("oldTag", &old)])
                                    .replace("//", "\n\n"),
                                "",
                                &old,
                                tr("common.rename"),
                                ConfirmAction::Library(LibraryAction::RenameTag(old.clone())),
                            )
                        },
                    )
                    .help(if fixed {
                        tr("library.builtInTagsCannotBeRenamed")
                    } else {
                        tr("library.renameOrMergeInto")
                    }),
                )
                .child(
                    skinned_button(
                        &format!("lib-tagman/delete/{tag}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(tr("common.delete")),
                        None,
                        24.0,
                        10.5,
                        fixed,
                        move |s| {
                            confirm(
                                s,
                                tr("library.deleteTag"),
                                tr_args("library.removeTagFromResources", &[("tag", &gone), ("count", &n)]),
                                tr("common.delete"),
                                LibraryAction::DeleteTag(gone.clone()),
                            )
                        },
                    )
                    .help(if fixed {
                        tr("library.builtInTagsCannotBeDeleted")
                    } else {
                        tr("library.removeThisTagFromAll")
                    }),
                ),
        );
    }

    if tags.is_empty() {
        rows = rows.child(el().w_full().py(20.0).center().child(quiet(&if all.is_empty() {
            tr("library.noTagsYetAddOne").to_string()
        } else {
            tr_args("library.noTagsMatch", &[("searchQuery", &m.search.text.trim())])
        })));
    }

    let body = col()
        .w_full()
        .px(18.0)
        .py(14.0)
        .gap(10.0)
        .child(tools)
        .children((!groups.is_empty()).then_some(similar))
        .child(
            col()
                .key("lib-tagman/list")
                .w_full()
                .h((s.viewport[1] - 330.0).clamp(140.0, 380.0))
                .pr(SCROLL_BAR_W)
                .scroll_with_bar(theme)
                .child(rows),
        );
    let mut said = tr_args("library.tagsShown", &[("shown", &tags.len()), ("count", &all.len())]);

    if !active.tags.is_empty() {
        said = format!(
            "{said} · {}",
            tr_args("library.activeFilters", &[("count", &active.tags.len())])
        );
    }

    let shut = |s: &mut AppState| s.lib_ui.tag_manager = None;
    let foot = row()
        .w_full()
        .center_y()
        .child(quiet(&said))
        .child(spacer())
        .child(skinned_button(
            "lib-tagman/done",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.done")),
            None,
            28.0,
            11.5,
            false,
            shut,
        ));
    Some(dialog(
        s,
        theme,
        "lib-tagman",
        620.0,
        tr("library.manageTags"),
        tr("library.tagsAcrossYourLibraryAnd"),
        body,
        foot,
        shut,
    ))
}

fn manager(s: &mut AppState) -> &mut TagManager {
    s.lib_ui.tag_manager.get_or_insert_with(Default::default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spellings_of_one_tag_become_the_most_used() {
        let tags: Vec<(String, usize)> = [("high gain", 2), ("High-Gain", 9), ("clean", 4), ("highgain", 1)]
            .map(|(t, n)| (t.to_string(), n))
            .into();
        let found = similar_tags(&tags, |t| t == "highgain");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].target, "High-Gain");
        assert_eq!(found[0].others, ["high gain"]);
        assert_eq!(found[0].all.len(), 3);
    }
}
