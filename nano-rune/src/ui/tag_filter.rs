//! The tag filter of every list that has one (`tagFilterMenu.ts`): a "Tags" button that says how many
//! are on, under it a searchable list of the tags with how many of the list carry each, and the ones
//! that are on as chips.

use rune::{Cursor, El, col, el, row, text, text_input};

use crate::app_state::{AppState, offered_preset_tags};
use crate::i18n::tr;
use crate::name_order::compare_names;
use crate::text_field::TextEdit;
use crate::theme::{Theme, set_alpha};
use crate::ui::library::chrome::{Ink, icon_button, link};
use crate::ui::library::model::{count_tags, grouped, same_text};
use crate::ui::library::toolbar::tool;
use crate::ui::library::{Popover, Surface, known_tags, list, only_type, set_filter, tag_manager};
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::widgets::icon_el;

/// A list that can be narrowed by tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagList {
    Library(Surface),
    /// The library under the preset name.
    PresetChooser,
    YourPresets,
    Community,
    Riffs,
}

impl TagList {
    fn prefix(self) -> &'static str {
        match self {
            Self::Library(on) => on.prefix(),
            Self::PresetChooser => "pc",
            Self::YourPresets => "tl",
            Self::Community => "com",
            Self::Riffs => "riff",
        }
    }

    pub fn anchor_key(self) -> String {
        format!("{}/tags", self.prefix())
    }

    fn ink(self, theme: &Theme) -> Ink {
        match self {
            Self::Library(on) => Ink::on(theme, on),
            Self::PresetChooser => Ink::dialog(theme),
            _ => Ink::on(theme, Surface::Page),
        }
    }

    /// The tags that are on, in name order but for the library's, which keeps the order they were chosen in.
    fn chosen(self, s: &AppState) -> Vec<String> {
        let mut tags: Vec<String> = match self {
            Self::Library(on) => return list(s, on).filter.tags.clone(),
            Self::PresetChooser | Self::YourPresets => s.preset_chooser_tags.iter().cloned().collect(),
            Self::Community => Some(s.client.ext.community_tag_filter.clone())
                .filter(|tag| !tag.is_empty())
                .into_iter()
                .collect(),
            Self::Riffs => s.jam_riff_selected_tags.iter().cloned().collect(),
        };

        tags.sort_by(|a, b| compare_names(a, b).then_with(|| a.cmp(b)));
        tags
    }

    /// The tags to offer, each with how many of the list carry it (0 shows no number).
    fn known(self, s: &AppState) -> Vec<(String, usize)> {
        match self {
            Self::Library(on) => known_tags(s, only_type(s, on)),
            Self::PresetChooser | Self::YourPresets => {
                offered_preset_tags(s.chooser_folder_presets(), &s.preset_chooser_tags)
            }
            Self::Community => crate::ui_shared::STANDARD_PRESET_TAGS
                .iter()
                .map(|tag| (tag.to_string(), 0))
                .collect(),
            Self::Riffs => {
                let of_each: Vec<Vec<String>> = s
                    .client
                    .ext
                    .riffs
                    .riffs
                    .iter()
                    .map(|riff| {
                        let mut own: Vec<String> = Vec::new();

                        for tag in riff.categories.iter().chain(&riff.tags) {
                            if !own.iter().any(|t| same_text(t, tag)) {
                                own.push(tag.clone());
                            }
                        }

                        own
                    })
                    .collect();
                count_tags(of_each.iter().map(Vec::as_slice))
            }
        }
    }

    fn toggle(self, s: &mut AppState, tag: &str) {
        match self {
            Self::Library(on) => set_filter(s, on, |f| f.toggle_tag(tag)),
            Self::PresetChooser | Self::YourPresets => {
                if !s.preset_chooser_tags.remove(tag) {
                    s.preset_chooser_tags.insert(tag.to_string());
                }
            }
            // One at a time, as the service filters by one: another takes its place.
            Self::Community => {
                let on = same_text(&s.client.ext.community_tag_filter, tag);
                s.client.ext.community_tag_filter = if on { String::new() } else { tag.to_string() };
                crate::ui::tones::refetch_community(s);
            }
            Self::Riffs => {
                let on = s.jam_riff_selected_tags.iter().find(|t| same_text(t, tag)).cloned();

                match on {
                    Some(on) => s.jam_riff_selected_tags.remove(&on),
                    None => s.jam_riff_selected_tags.insert(tag.to_string()),
                };
            }
        }
    }

    fn clear(self, s: &mut AppState) {
        match self {
            Self::Library(on) => set_filter(s, on, |f| f.tags.clear()),
            Self::PresetChooser | Self::YourPresets => s.preset_chooser_tags.clear(),
            Self::Community => {
                s.client.ext.community_tag_filter.clear();
                crate::ui::tones::refetch_community(s);
            }
            Self::Riffs => s.jam_riff_selected_tags.clear(),
        }
    }
}

/// The "Tags" button.
pub fn button(s: &AppState, theme: &Theme, of: TagList) -> El {
    tool(
        s,
        theme,
        of.ink(theme),
        &of.anchor_key(),
        tr("common.tags"),
        of.chosen(s).len(),
        false,
        true,
        tr("library.filterByTag"),
        move |s| {
            s.dropdown = None;
            s.lib_ui.popover = Some(Popover::Tags(of));
            s.lib_ui.tag_find = TextEdit::new("");
            s.pending_focus_key = Some("lib-pop/find".to_string());
        },
    )
}

/// One thing that narrows a list, with an ✕ that drops it.
pub fn chip(
    s: &AppState,
    theme: &Theme,
    ink: Ink,
    key: &str,
    label: &str,
    drop: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .h(22.0)
        .pl(9.0)
        .pr(3.0)
        .gap(3.0)
        .center_y()
        .radius(11.0)
        .fill(theme.accent_tint())
        .border(1.0, set_alpha(theme.accent(), 0.55))
        .child(text(label).font(theme.ui_font(11.0, 500.0)).color(ink.text))
        .child(
            icon_button(
                s,
                key,
                "ui-close",
                8.0,
                ink.secondary,
                ink.hover(),
                tr("library.removeThisFilter"),
                drop,
            )
            .size(17.0, 17.0),
        )
}

/// The tags that are on; nothing while there are none.
pub fn chips(s: &AppState, theme: &Theme, of: TagList) -> Vec<El> {
    let chosen = of.chosen(s);

    if chosen.is_empty() {
        return Vec::new();
    }

    let mut out: Vec<El> = chosen
        .into_iter()
        .map(|tag| {
            let key = format!("{}/chip/{tag}", of.prefix());
            let label = tag.clone();
            chip(s, theme, of.ink(theme), &key, &label, move |s| of.toggle(s, &tag))
        })
        .collect();

    // Community has a Clear of its own beside them.
    if of != TagList::Community {
        out.push(link(
            theme,
            &format!("{}/chip/all", of.prefix()),
            tr("common.clearAll"),
            11.0,
            "",
            move |s| of.clear(s),
        ));
    }

    out
}

/// Every tag with its count, in name order. One that is on and that nothing carries any more is there
/// too, to be turned off.
fn choices(known: Vec<(String, usize)>, chosen: &[String]) -> Vec<(String, usize)> {
    let mut all: Vec<(String, usize)> = chosen
        .iter()
        .filter(|tag| !known.iter().any(|k| same_text(&k.0, tag)))
        .map(|tag| (tag.clone(), 0))
        .collect();
    all.extend(known);
    all.sort_by(|a, b| compare_names(&a.0, &b.0).then_with(|| a.0.cmp(&b.0)));
    all
}

/// What the button opens (`library/popovers.rs` frames it). It stays open while tags are turned on and off.
pub fn menu(s: &AppState, theme: &Theme, of: TagList) -> El {
    let find = s.lib_ui.tag_find.text.trim().to_lowercase();
    let chosen = of.chosen(s);
    let mut rows = col().w_full().gap(1.0);
    let mut found = 0;

    for (tag, count) in choices(of.known(s), &chosen) {
        if !find.is_empty() && !tag.to_lowercase().contains(&find) {
            continue;
        }

        found += 1;

        // A preset's tags are told apart by their capitals, as its filter matches them.
        let picked = match of {
            TagList::PresetChooser | TagList::YourPresets => chosen.contains(&tag),
            _ => chosen.iter().any(|t| same_text(t, &tag)),
        };

        let label = tag.clone();
        rows = rows.child(
            row()
                .key(format!("lib-pop/tag/{tag}"))
                .role("checkbox")
                .focusable(true)
                .w_full()
                .h(26.0)
                .px(6.0)
                .gap(7.0)
                .center_y()
                .radius(5.0)
                .hover_fill(Ink::dialog(theme).hover())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| of.toggle(s, &tag))
                .child(el().w(12.0).child(if picked {
                    icon_el(&s.assets, "ui-check", 11.0, theme.accent())
                } else {
                    el()
                }))
                .child(
                    text(label)
                        .font(theme.ui_font(12.0, if picked { 600.0 } else { 400.0 }))
                        .color(theme.modal_text())
                        .truncate()
                        .grow(1.0)
                        .w(0.0)
                        .min_w(0.0),
                )
                .children((count > 0).then(|| {
                    text(grouped(count))
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.modal_text_muted())
                })),
        );
    }

    if found == 0 {
        rows = rows.child(
            el().py(12.0).px(6.0).child(
                text(if find.is_empty() {
                    tr("library.noTagsYet")
                } else {
                    tr("library.noTagMatches")
                })
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_muted()),
            ),
        );
    }

    let manage = match of {
        TagList::Library(on) => Some(link(
            theme,
            "lib-pop/manage",
            tr("common.manageTags"),
            11.5,
            "",
            move |s| tag_manager::open(s, on),
        )),
        _ => None,
    };

    col()
        .w_full()
        .gap(9.0)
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
                    text_input(&s.lib_ui.tag_find, theme.ui_font(12.0, 400.0))
                        .key("lib-pop/find")
                        .single_line()
                        .label(tr("library.findATag2"))
                        .help(tr("library.findATag2"))
                        .placeholder(tr("library.findATag"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.lib_ui.tag_find),
                ),
        )
        .child(
            col()
                .key("lib-pop/list")
                .w_full()
                .max_h(230.0)
                .pr(SCROLL_BAR_W)
                .scroll_with_bar(theme)
                .child(rows),
        )
        .children(manage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_that_is_on_can_always_be_taken_off() {
        let shown = choices(
            vec![("Live".into(), 2), ("Clean".into(), 4)],
            &["Gone".into(), "live".into()],
        );
        assert_eq!(
            shown,
            [
                ("Clean".to_string(), 4),
                ("Gone".to_string(), 0),
                ("Live".to_string(), 2)
            ]
        );
    }
}
