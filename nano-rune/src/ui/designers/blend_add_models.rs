//! The blend editor's Add Models dialog (`blendEditor/addModels.ts`): the library's NAM models, by
//! pack and name, several at once.

use super::blend_editor_run::*;
use super::*;
use crate::app_state::DropdownItem;
use crate::model::LibraryResource;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::widgets::dropdown;
use std::collections::HashSet;

/// The pack choice for models that came in none.
const NO_PACK: &str = "-";

fn pack_title(r: &LibraryResource) -> String {
    let id = r.pack_key.strip_prefix("tone:").unwrap_or(&r.pack_key);

    if !r.pack_title.is_empty() {
        r.pack_title.clone()
    } else if id.is_empty() {
        String::new()
    } else {
        tr_args("blends.pack", &[("value", &id)])
    }
}

pub(super) fn arch(version: &str) -> &'static str {
    match version.trim().to_uppercase().as_str() {
        "1" | "A1" => "A1",
        "2" | "A2" => "A2",
        _ => "",
    }
}

/// The models with a file, one of each: the copy already in the blend stands for its doubles.
fn models<'a>(all: &'a [LibraryResource], in_blend: &HashSet<&str>) -> Vec<&'a LibraryResource> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<&LibraryResource> = Vec::new();
    let (used, others): (Vec<_>, Vec<_>) = all.iter().partition(|r| in_blend.contains(r.id.as_str()));

    for r in used.into_iter().chain(others) {
        let hash = r.content_hash.trim().to_lowercase();
        let path = r.file_path.replace('\\', "/").to_lowercase();
        let keys = [format!("h:{hash}"), format!("p:{path}")];
        let known = keys.iter().any(|k| k.len() > 2 && seen.contains(k));
        seen.extend(keys.into_iter().filter(|k| k.len() > 2));

        if !r.file_missing && (!known || in_blend.contains(r.id.as_str())) {
            out.push(r);
        }
    }

    out
}

fn shown<'a>(models: &[&'a LibraryResource], query: &str, pack: &str) -> Vec<&'a LibraryResource> {
    let query = query.trim().to_lowercase();
    let mut out: Vec<&LibraryResource> = models
        .iter()
        .copied()
        .filter(|r| match pack {
            "" => true,
            NO_PACK => r.pack_key.is_empty(),
            pack => r.pack_key == pack,
        })
        .filter(|r| {
            query.is_empty()
                || format!("{} {} {}", r.name, pack_title(r), r.category)
                    .to_lowercase()
                    .contains(&query)
        })
        .collect();
    out.sort_by_cached_key(|r| if r.name.is_empty() { &r.id } else { &r.name }.to_lowercase());
    out
}

fn pick(s: &mut AppState) -> Option<&mut BlendModelPick> {
    s.blend_editor.edit.as_mut()?.pick.as_mut()
}

pub(super) fn build_add_models(s: &AppState, theme: &Theme, e: &BlendEdit) -> Option<El> {
    let p = e.pick.as_ref()?;
    let in_blend: HashSet<&str> = e.data.rows.iter().map(|r| r.id.as_str()).collect();
    let library = s.client.resources.get("nam").map(Vec::as_slice).unwrap_or_default();
    let models = models(library, &in_blend);
    let list = shown(&models, &p.search.text, &p.pack);

    // "All packs", then the packs the blend already uses, then every other, by name.
    let used: HashSet<&str> = library
        .iter()
        .filter(|r| in_blend.contains(r.id.as_str()))
        .map(|r| r.pack_key.as_str())
        .collect();
    let mut packs: Vec<(String, String)> = Vec::new();

    for r in &models {
        if !r.pack_key.is_empty() && !packs.iter().any(|p| p.0 == r.pack_key) {
            packs.push((r.pack_key.clone(), pack_title(r)));
        }
    }

    packs.sort_by_cached_key(|(id, title)| (!used.contains(id.as_str()), title.to_lowercase()));
    packs.insert(0, (String::new(), tr("blends.allPacks").to_string()));

    if models.iter().any(|r| r.pack_key.is_empty()) {
        packs.push((NO_PACK.to_string(), tr("blends.notFromAPack").to_string()));
    }

    let pack_label = packs
        .iter()
        .find(|c| c.0 == p.pack)
        .map_or(tr("blends.allPacks"), |c| c.1.as_str())
        .to_string();
    let items = packs
        .iter()
        .map(|c| {
            let mut item = DropdownItem::new(c.1.as_str(), c.0 == p.pack);

            if used.contains(c.0.as_str()) && !c.0.is_empty() {
                item.subtitle = Some(tr("blends.inBlend").to_string());
            }

            item
        })
        .collect();
    let pack_ids: Vec<String> = packs.into_iter().map(|c| c.0).collect();

    let search = row()
        .grow(1.0)
        .min_w(180.0)
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(icon_el(&s.assets, "ui-search", 12.0, theme.modal_text_muted()))
        .child(
            text_input(&p.search, theme.ui_font(11.5, 400.0))
                .key("be/am/search")
                .single_line()
                .label(tr("common.searchModels"))
                .placeholder(tr("common.searchModels"), theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut pick(s).expect("the dialog is open").search),
        );
    let bar = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(search)
        .child(dropdown(
            "be/am/pack",
            s,
            theme,
            &pack_label,
            Some(200.0),
            28.0,
            items,
            move |s, i| {
                if let (Some(p), Some(id)) = (pick(s), pack_ids.get(i)) {
                    p.pack = id.clone();
                }
            },
        ))
        .children(s.client.ext.feature_enabled("onlineTones").then(|| {
            skinned_button(
                "be/am/t3k",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-search"),
                Some(tr("blends.tone3000")),
                None,
                28.0,
                10.5,
                false,
                |s| {
                    if let Some(e) = s.blend_editor.edit.as_mut() {
                        e.pick = None;
                    }

                    pick_from_tone3000(s);
                },
            )
            .help(tr("blends.findModelsOnTone3000And"))
        }));

    let addable: Vec<String> = list
        .iter()
        .filter(|r| !in_blend.contains(r.id.as_str()))
        .map(|r| r.id.clone())
        .collect();
    let all = !addable.is_empty() && addable.iter().all(|id| p.picked.contains(id));
    let count = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            row()
                .key("be/am/all")
                .role("checkbox")
                .checked(all)
                .focusable(true)
                .label(tr("blends.selectAllShown"))
                .gap(6.0)
                .center_y()
                .child(tick(s, theme, all, addable.is_empty()))
                .child(
                    text(tr("blends.selectAllShown"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text_secondary()),
                )
                .on_press(move |s: &mut AppState| {
                    if let Some(p) = pick(s) {
                        for id in &addable {
                            if all {
                                p.picked.remove(id);
                            } else {
                                p.picked.insert(id.clone());
                            }
                        }
                    }
                }),
        )
        .child(spacer())
        .child(
            text(tr_args("blends.shown", &[("count", &list.len())]))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted()),
        );

    // What each line shows is worked out here, and only the lines in view are built.
    let lines: Vec<(String, String, String, bool)> = list
        .iter()
        .map(|r| {
            let used = in_blend.contains(r.id.as_str());
            let name = if r.name.is_empty() { &r.id } else { &r.name };
            let meta = if used {
                tr("blends.inBlend").to_string()
            } else {
                [pack_title(r).as_str(), arch(&r.architecture_version)]
                    .into_iter()
                    .filter(|w| !w.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
            };
            (r.id.clone(), name.clone(), meta, used)
        })
        .collect();
    let rows = if lines.is_empty() {
        col().w_full().py(24.0).items_center().child(
            text(tr("blends.noModelsMatch"))
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.modal_text_muted()),
        )
    } else {
        let theme = *theme;
        let ids: Vec<String> = lines.iter().map(|l| l.0.clone()).collect();
        col()
            .key("be/am/rows")
            .w_full()
            .growth(rune::GrowthSpec::default())
            .virtual_rows(
                lines.len(),
                30.0,
                move |_: &AppState, i| format!("be/am/m/{}", ids.get(i).map_or("", String::as_str)).into(),
                move |s: &AppState, i| lines.get(i).map_or_else(el, |line| model_line(s, &theme, line)),
            )
    };
    let picked = p.picked.len();
    let add_words = if picked == 0 {
        tr("common.add").to_string()
    } else {
        tr_args("common.add2", &[("count", &picked)])
    };
    let card = col()
        .key("be/am/card")
        .w(s.fit_w(620.0))
        .h(s.fit_h(560.0))
        .padding(16.0)
        .gap(10.0)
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
                    text(tr("blends.addModels"))
                        .font(theme.title_font(14.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    skinned_button(
                        "be/am/x",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(24.0),
                        24.0,
                        12.0,
                        false,
                        close,
                    )
                    .help(tr("common.close")),
                ),
        )
        .child(bar)
        .child(count)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .radius(6.0)
                .border(1.0, theme.modal_border())
                .pr(SCROLL_BAR_W)
                .key("be/am/scroll")
                .scroll_with_bar(theme)
                .child(rows),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(spacer())
                .child(skinned_button(
                    "be/am/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.0,
                    false,
                    close,
                ))
                .child(skinned_button(
                    "be/am/add",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    None,
                    Some(&add_words),
                    None,
                    28.0,
                    11.0,
                    picked == 0,
                    |s| {
                        let picked = s.blend_editor.edit.as_mut().and_then(|e| e.pick.take());

                        if let Some(p) = picked {
                            add_to_blend(s, &p.picked.into_iter().collect::<Vec<_>>());
                        }
                    },
                )),
        );
    Some(
        el().key("be/am/backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .fill(argb(0x80000000))
            .on_press(close)
            .child(card),
    )
}

fn close(s: &mut AppState) {
    if let Some(e) = s.blend_editor.edit.as_mut() {
        e.pick = None;
    }
}

fn tick(s: &AppState, theme: &Theme, on: bool, off: bool) -> El {
    let box_el = el()
        .size(14.0, 14.0)
        .center()
        .radius(3.0)
        .border(1.0, if on { theme.accent() } else { theme.modal_border() })
        .opacity(if off { 0.45 } else { 1.0 });

    if on {
        box_el
            .fill(theme.accent())
            .child(icon_el(&s.assets, "ui-check", 9.0, theme.modal_bg()))
    } else {
        box_el.fill(theme.input())
    }
}

fn model_line(s: &AppState, theme: &Theme, (id, name, meta, used): &(String, String, String, bool)) -> El {
    let picked = s
        .blend_editor
        .edit
        .as_ref()
        .and_then(|e| e.pick.as_ref())
        .is_some_and(|p| p.picked.contains(id));
    let line = row()
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .role("checkbox")
        .checked(picked || *used)
        .label(name.as_str())
        .child(tick(s, theme, picked || *used, *used))
        .child(
            text(name.as_str())
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.modal_text())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            text(meta.as_str())
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.modal_text_muted())
                .truncate()
                .max_w(240.0),
        );

    if *used {
        return line.opacity(0.6);
    }

    let id = id.clone();
    line.focusable(true)
        .hover_fill(theme.modal_bg_raised())
        .on_press(move |s: &mut AppState| {
            if let Some(p) = pick(s)
                && !p.picked.remove(&id)
            {
                p.picked.insert(id.clone());
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, name: &str, hash: &str, pack: &str) -> LibraryResource {
        LibraryResource {
            id: id.to_string(),
            name: name.to_string(),
            content_hash: hash.to_string(),
            pack_key: pack.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn doubles_are_listed_once_and_the_one_in_the_blend_stays() {
        let mut gone = model("d", "D", "", "");
        gone.file_missing = true;
        let all = [
            model("a", "B", "1", "tone:7"),
            model("b", "A copy", "1", "tone:7"),
            model("c", "C", "2", ""),
            gone,
        ];
        let ids = |list: Vec<&LibraryResource>| list.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        let free = models(&all, &HashSet::new());
        assert_eq!(ids(shown(&free, "", "")), ["a", "c"]);
        let used = models(&all, &HashSet::from(["b"]));
        assert_eq!(ids(shown(&used, "", "")), ["b", "c"]);
        assert_eq!(ids(shown(&used, "", NO_PACK)), ["c"]);
        assert_eq!(ids(shown(&used, "", "tone:7")), ["b"]);
        assert_eq!(ids(shown(&used, "PACK 7", "")), ["b"]);
    }
}
