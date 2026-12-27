//! What a mapping's target is picked from: a search box over the playing preset's effects, the app's
//! controls, and every effect behind a heading that opens (`automationTargetList.ts`).
use super::midi_slots::*;
use super::*;
use crate::text_field::TextEdit;
use crate::ui::dialog::take_focus;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use std::rc::Rc;

const ROW_H: f32 = 32.0;
const TOUCH_ROW_H: f32 = 44.0;
const SEARCH: &str = "midi/target-search";

#[derive(Clone, Debug, PartialEq)]
enum Line {
    Section(TargetSection),
    Group(String),
    Target(TargetOption),
}

/// Starts a choice afresh: nothing searched, every effect folded away.
pub(super) fn open_target_list(s: &mut AppState) {
    s.midi_target_search = TextEdit::new("");
    s.midi_all_effects_open = false;
    s.pending_focus_key = Some(SEARCH.to_string());
}

/// The lines shown for a search: all of its words in a target's name or group, each target once.
fn lines(options: Vec<TargetOption>, search: &str, all_effects: bool) -> Vec<Line> {
    let search = search.trim().to_lowercase();
    let searching = !search.is_empty();
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut section = None;
    let mut group = String::new();

    for o in options {
        if searching {
            let named = format!("{}\n{}", o.label, o.group).to_lowercase();

            if !search.split_whitespace().all(|word| named.contains(word)) || !seen.insert(o.address.clone()) {
                continue;
            }
        }

        if section != Some(o.section) {
            section = Some(o.section);
            group.clear();
            out.push(Line::Section(o.section));
        }

        if o.section == TargetSection::Effects && !searching {
            if !all_effects {
                continue;
            }

            if group != o.group {
                group.clone_from(&o.group);
                out.push(Line::Group(group.clone()));
            }
        }

        out.push(Line::Target(o));
    }

    out
}

/// The search box and the list under it, as tall as the room it is given. `current` is marked.
pub(super) fn target_list(
    s: &AppState,
    theme: &Theme,
    options: Vec<TargetOption>,
    current: &str,
    on_choose: impl Fn(&mut AppState, &str, &str) + 'static,
) -> El {
    let searching = !s.midi_target_search.text.trim().is_empty();
    let lines = lines(options, &s.midi_target_search.text, s.midi_all_effects_open);
    let search = row()
        .w_full()
        .h(30.0)
        .px(10.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(
            text_input(&s.midi_target_search, theme.ui_font(12.0, 400.0))
                .key(SEARCH)
                .single_line()
                .label(tr("midi.searchControls"))
                .help(tr("midi.searchControls"))
                .placeholder(tr("midi.searchControls"), theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_layout_tx(|s: &mut AppState, _, tx| take_focus(s, tx, SEARCH))
                .on_edit(|s: &mut AppState| &mut s.midi_target_search),
        );
    let list = if lines.is_empty() {
        el().w_full().py(24.0).center().child(
            text(tr("midi.noControlsMatch"))
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.modal_text_muted()),
        )
    } else {
        rows(s, theme, lines, searching, current, on_choose)
    };
    col().w_full().grow(1.0).min_h(0.0).gap(8.0).child(search).child(
        col()
            .key("midi/target-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .pr(SCROLL_BAR_W)
            .scroll_with_bar(theme)
            .child(list),
    )
}

fn rows(
    s: &AppState,
    theme: &Theme,
    lines: Vec<Line>,
    searching: bool,
    current: &str,
    on_choose: impl Fn(&mut AppState, &str, &str) + 'static,
) -> El {
    let height = if s.client.ext.touch_controls() {
        TOUCH_ROW_H
    } else {
        ROW_H
    };
    let (theme, current) = (theme.clone(), current.to_string());
    let on_choose = Rc::new(on_choose);
    let keys: Vec<String> = lines
        .iter()
        .map(|line| match line {
            Line::Section(section) => format!("midi/section/{section:?}"),
            Line::Group(group) => format!("midi/group/{group}"),
            Line::Target(o) => format!("midi/target/{:?}/{}", o.section, o.address),
        })
        .collect();
    let row_keys = keys.clone();
    col().w_full().growth(rune::GrowthSpec::default()).virtual_rows(
        lines.len(),
        height,
        move |_: &AppState, i| keys.get(i).cloned().unwrap_or_default().into(),
        move |s: &AppState, i| {
            let line = row().w_full().h(height).px(8.0).center_y();
            let key = row_keys.get(i).cloned().unwrap_or_default();

            match lines.get(i) {
                Some(Line::Section(section)) => {
                    let name = text(section.label())
                        .font(theme.ui_font(12.0, 700.0))
                        .color(theme.modal_text())
                        .truncate();

                    if *section != TargetSection::Effects || searching {
                        return line.child(name);
                    }

                    let icon = if s.midi_all_effects_open {
                        "ui-chevron-down"
                    } else {
                        "ui-chevron-right"
                    };
                    line.key(key)
                        .role("button")
                        .focusable(true)
                        .gap(6.0)
                        .radius(6.0)
                        .hover_fill(theme.accent_tint())
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| s.midi_all_effects_open = !s.midi_all_effects_open)
                        .child(icon_el(&s.assets, icon, 9.0, theme.modal_text_secondary()))
                        .child(name)
                }
                Some(Line::Group(group)) => line.items_end().pb(5.0).child(
                    text(group.to_uppercase())
                        .font(theme.ui_font(11.0, 700.0).tracking(0.5))
                        .color(theme.modal_text_muted())
                        .truncate(),
                ),
                Some(Line::Target(o)) => {
                    let (choose, address, label) = (on_choose.clone(), o.address.clone(), o.label.clone());
                    let chosen = o.address == current;
                    line.key(key)
                        .role("button")
                        .focusable(true)
                        .px(14.0)
                        .radius(6.0)
                        .fill(if chosen {
                            theme.accent_tint()
                        } else {
                            Color::TRANSPARENT
                        })
                        .hover_fill(theme.accent_tint())
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| choose(s, &address, &label))
                        .child(
                            text(o.label.as_str())
                                .font(theme.ui_font(12.5, 500.0))
                                .color(if chosen { theme.accent() } else { theme.modal_text() })
                                .min_w(0.0)
                                .truncate(),
                        )
                }
                None => el(),
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn option(section: TargetSection, group: &str, address: &str, label: &str) -> TargetOption {
        TargetOption {
            address: address.into(),
            label: label.into(),
            group: group.into(),
            section,
        }
    }

    fn options() -> Vec<TargetOption> {
        use TargetSection::*;
        vec![
            option(Preset, "Amp", "node.amp.gain", "Amp: Gain"),
            option(App, "Pads", "setlist.preset1", "Pad 1"),
            option(Effects, "Amps", "node.amp.gain", "Amp: Gain"),
            option(Effects, "Drives", "node.fuzz.gain", "Fuzz: Gain"),
        ]
    }

    fn named(lines: &[Line]) -> Vec<&str> {
        lines
            .iter()
            .map(|line| match line {
                Line::Section(TargetSection::Preset) => "[preset]",
                Line::Section(TargetSection::App) => "[app]",
                Line::Section(TargetSection::Effects) => "[effects]",
                Line::Section(TargetSection::Current) => "[current]",
                Line::Group(group) => group.as_str(),
                Line::Target(o) => o.label.as_str(),
            })
            .collect()
    }

    #[test]
    fn every_effect_waits_behind_its_heading() {
        let shut = ["[preset]", "Amp: Gain", "[app]", "Pad 1", "[effects]"];
        assert_eq!(named(&lines(options(), "", false)), shut);
        let open = lines(options(), "", true);
        assert_eq!(
            named(&open)[4..],
            ["[effects]", "Amps", "Amp: Gain", "Drives", "Fuzz: Gain"]
        );
    }

    #[test]
    fn a_search_looks_everywhere_and_names_a_target_once() {
        let found = lines(options(), "gain", false);
        assert_eq!(named(&found), ["[preset]", "Amp: Gain", "[effects]", "Fuzz: Gain"]);
        assert_eq!(named(&lines(options(), "pad 1", false)), ["[app]", "Pad 1"]);
        assert!(lines(options(), "setlist.preset1", false).is_empty());
    }
}
