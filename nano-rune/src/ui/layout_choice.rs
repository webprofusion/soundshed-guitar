//! The layout picker: which layout an effect shows, and where that is remembered (`layoutPicker.ts`).

use crate::app_state::AppState;
use crate::i18n::{tr, tr_args, tr_upper};
use crate::layout_rules::*;
use crate::layouts::{
    LayoutLibraryEntry, available_layouts_for_node, lookup_keys_for_node, node_blend_id, rule_key_for_node,
};
use crate::model::*;
use crate::text_field::TextEdit;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::designers::{open_layout_copy, open_layout_designer_for};
use crate::ui::layout_switch::{shown_name, store_rules, stored_rules};
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button};
use rune::{Color, Cursor, El, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};

/// The picker's Apply: remembers the chosen layout for the chosen scope.
fn apply_choice(s: &mut AppState, lookup_key: &str, layout_id: &str, layout_name: &str) {
    let mut rule = LayoutPreferenceRule::new(lookup_key, &s.layout_picker_scope, layout_id);

    match rule.scope.as_str() {
        "keyword" => {
            rule.keyword = s.layout_picker_keyword.text.trim().to_lowercase();

            if rule.keyword.is_empty() {
                s.client.set_toast(tr("layouts.enterAMakeOrModel"));
                return;
            }
        }
        "preset" => {
            rule.preset_id = s.client.active_preset_id.clone();
            rule.preset_name = s.client.preset_title();

            if rule.preset_id.is_empty() {
                s.client.set_toast(tr("layouts.saveThePresetBeforePinning"));
                return;
            }
        }
        _ => {}
    }

    let rules = with_rule(stored_rules(s), rule);
    store_rules(s, &rules);
    s.client
        .set_toast(tr_args("layouts.layoutSetTo", &[("blendId", &layout_name)]));
    s.layout_picker_open = false;
}

/// A line that says which rule, if any, chose what shows now.
fn source_note(choice: &LayoutChoice) -> String {
    match choice.source {
        LayoutSource::Preset => tr("layouts.currentlySetByAPreset").to_string(),
        LayoutSource::Keyword => {
            let keyword = choice.rule.map_or("", |r| r.keyword.as_str());
            tr_args("layouts.currentlySetByTheKeyword", &[("keyword", &keyword)])
        }
        LayoutSource::EffectType => tr("layouts.currentlySetForThisEffect").to_string(),
        LayoutSource::LibraryDefault => tr("layouts.currentlyUsingTheLayoutLibrary").to_string(),
        LayoutSource::None => tr("layouts.noLayoutPreferenceSetShowing").to_string(),
    }
}

/// One line of the picker's list. `buttons` go after the name, before the tick.
#[allow(clippy::too_many_arguments)]
fn option_row(
    s: &AppState,
    theme: &Theme,
    id: &str,
    name: &str,
    meta: String,
    factory: bool,
    selected: bool,
    picture: El,
    buttons: Vec<El>,
) -> El {
    let picked = id.to_string();
    let edge = if selected {
        set_alpha(theme.accent(), 0.5)
    } else {
        theme.modal_border()
    };
    let badge = factory.then(|| {
        el().px(5.0).py(1.0).radius(4.0).fill(theme.input()).child(
            text(tr("common.factory"))
                .font(theme.ui_font(8.5, 600.0))
                .color(theme.modal_text_secondary()),
        )
    });
    row()
        .key(format!("lp/opt/{id}"))
        .role("option")
        .label(name)
        .focusable(true)
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(if selected {
            theme.accent_tint()
        } else {
            Color::TRANSPARENT
        })
        .border(1.0, edge)
        .hover_fill(set_alpha(theme.modal_text(), 0.06))
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| s.layout_picker_selected_id = picked.clone())
        .child(picture)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(name)
                                .font(theme.ui_font(12.0, 600.0))
                                .color(if selected { theme.accent() } else { theme.modal_text() })
                                .min_w(0.0)
                                .truncate(),
                        )
                        .children(badge),
                )
                .child(
                    text(meta)
                        .font(theme.ui_font(10.0, 400.0))
                        .color(theme.modal_text_muted())
                        .truncate(),
                ),
        )
        .children(buttons)
        .child(if selected {
            icon_el(&s.assets, "ui-check", 12.0, theme.accent())
        } else {
            el().size(12.0, 12.0)
        })
}

fn layout_row(s: &AppState, theme: &Theme, node: &GraphNode, entry: &LayoutLibraryEntry, selected: bool) -> El {
    let layout = &entry.layout;
    let name = shown_name(entry);
    let author = if layout.author.is_empty() {
        String::new()
    } else {
        tr_args("common.by2", &[("author", &layout.author)])
    };
    let meta = tr_args(
        "layouts.controls2",
        &[
            ("count", &layout.controls.len()),
            ("width", &layout.width),
            ("height", &layout.height),
            ("author", &author),
        ],
    );
    let thumb = (!layout.thumbnail_data_url.is_empty())
        .then(|| {
            s.assets
                .image_data_url(&entry.layout_id, &layout.thumbnail_data_url, 120.0)
        })
        .flatten();
    let frame = el().size(44.0, 28.0).radius(4.0);

    let picture = match thumb {
        Some(px) => frame.clip_rounded(4.0).pixels_fit(&px, SurfaceFit::Fill),
        None => frame
            .center()
            .fill(theme.input())
            .child(icon_el(&s.assets, "ui-theme", 13.0, theme.accent())),
    };

    let mut buttons = Vec::new();

    if s.client.ext.feature_enabled("effectLayouts") {
        let tool = |key: String, icon: &str, help: String, copy: bool| {
            let (kind, blend, id) = (node.node_type.clone(), node_blend_id(node), entry.layout_id.clone());
            skinned_button(
                &key,
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some(icon),
                None,
                Some(24.0),
                24.0,
                11.0,
                false,
                move |s| {
                    s.layout_picker_open = false;

                    if copy {
                        open_layout_copy(s, &kind, &blend, &id);
                    } else {
                        open_layout_designer_for(s, &kind, &blend, &id, "");
                    }
                },
            )
            .help(help)
        };
        let edit = if entry.is_factory {
            "layouts.editACopyOfIn"
        } else {
            "layouts.editInTheLayoutDesigner"
        };
        buttons.push(tool(
            format!("lp/dup/{}", entry.layout_id),
            "ui-copy",
            tr_args("layouts.duplicateAsANewLayout", &[("name", &name)]),
            true,
        ));
        buttons.push(tool(
            format!("lp/edit/{}", entry.layout_id),
            "ui-edit",
            tr_args(edit, &[("name", &name)]),
            false,
        ));
    }

    option_row(
        s,
        theme,
        &entry.layout_id,
        name,
        meta,
        entry.is_factory,
        selected,
        picture,
        buttons,
    )
}

/// What the choice is remembered for: a radio line each, and the keyword under the last.
fn scope_section(s: &AppState, theme: &Theme, match_text: &str) -> El {
    let has_preset = !s.client.active_preset_id.is_empty();
    let preset = if has_preset {
        tr_args("layouts.onlyThePreset", &[("presetId", &s.client.preset_title())])
    } else {
        tr("layouts.onlyThisPresetSaveThe").to_string()
    };
    let radio = |id: &'static str, label: String, enabled: bool| {
        let on = s.layout_picker_scope == id;
        let ring = if on { theme.accent() } else { theme.modal_border() };
        let mut dot = el().size(12.0, 12.0).radius(6.0).border(1.5, ring).center();

        if on {
            dot = dot.child(el().size(6.0, 6.0).radius(3.0).fill(theme.accent()));
        }

        let line = row()
            .key(format!("lp/sc/{id}"))
            .role("radio")
            .label(label.as_str())
            .checked(on)
            .w_full()
            .py(3.0)
            .gap(7.0)
            .center_y()
            .child(dot)
            .child(
                text(label)
                    .font(theme.ui_font(11.0, 500.0))
                    .color(if enabled {
                        theme.modal_text()
                    } else {
                        theme.modal_text_muted()
                    })
                    .min_w(0.0)
                    .truncate(),
            );

        if enabled {
            line.focusable(true)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.layout_picker_scope = id.to_string())
        } else {
            line
        }
    };
    let mut out = col()
        .w_full()
        .gap(2.0)
        .child(
            text(tr_upper("layouts.rememberThisFor"))
                .font(theme.ui_font(9.0, 700.0).tracking(0.7))
                .color(theme.modal_text_muted()),
        )
        .child(radio(
            "effectType",
            tr("layouts.everyUseOfThisEffect").to_string(),
            true,
        ))
        .child(radio("preset", preset, has_preset))
        .child(radio("keyword", tr("layouts.ampsFxMatchingAKeyword").to_string(), true));

    if s.layout_picker_scope == "keyword" {
        out = out.child(
            row()
                .w_full()
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.layout_picker_keyword, theme.ui_font(11.5, 400.0))
                        .single_line()
                        .label(tr("layouts.makeOrModelKeyword"))
                        .placeholder(tr("layouts.eGTwinAc30Rectifier"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.layout_picker_keyword),
                ),
        );
    }

    let words = suggest_layout_keywords(match_text).into_iter().map(|word| {
        skinned_button(
            &format!("lp/kw/{word}"),
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some(&word),
            None,
            20.0,
            9.0,
            false,
            {
                let word = word.clone();
                move |s| {
                    s.layout_picker_keyword = TextEdit::new(&word);
                    s.layout_picker_scope = "keyword".to_string();
                }
            },
        )
    });
    out.child(row().w_full().pt(2.0).gap(4.0).flex_wrap().children(words))
}

fn rules_list(s: &AppState, theme: &Theme, rules: &[&LayoutPreferenceRule], available: &[&LayoutLibraryEntry]) -> El {
    let note = |key: &str| {
        text(tr(key))
            .font(theme.ui_font(10.5, 400.0))
            .color(theme.modal_text_muted())
            .w_full()
            .wrap()
    };

    if rules.is_empty() {
        return col().w_full().py(18.0).child(note("layouts.noSavedRulesForThis"));
    }

    let lines = rules.iter().enumerate().map(|(i, r)| {
        let scope = match r.scope.as_str() {
            "preset" => {
                let preset = if r.preset_name.is_empty() {
                    &r.preset_id
                } else {
                    &r.preset_name
                };
                tr_args("layouts.preset", &[("presetId", preset)])
            }
            "keyword" => tr_args("layouts.matching", &[("keyword", &r.keyword)]),
            _ => tr("layouts.thisEffectType").to_string(),
        };

        let shows = if r.layout_id == STANDARD_LAYOUT_ID {
            tr("common.standardControls")
        } else {
            available
                .iter()
                .find(|e| e.layout_id == r.layout_id)
                .map_or(tr("layouts.thatLayoutIsNoLonger"), |e| shown_name(e))
        };
        let gone = (*r).clone();
        row()
            .key(format!("lp/rule/{i}"))
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(6.0)
            .center_y()
            .radius(5.0)
            .fill(theme.modal_bg_raised())
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(
                        text(scope)
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.modal_text())
                            .truncate(),
                    )
                    .child(
                        text(format!("→ {shows}"))
                            .font(theme.ui_font(10.5, 400.0))
                            .color(theme.modal_text_secondary())
                            .truncate(),
                    ),
            )
            .child(
                skinned_button(
                    &format!("lp/rule-rm/{i}"),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(20.0),
                    20.0,
                    9.0,
                    false,
                    move |s| {
                        let mut rules = stored_rules(s);
                        rules.retain(|r| !r.same_target(&gone));
                        store_rules(s, &rules);
                    },
                )
                .help(tr("layouts.deleteRule")),
            )
    });
    col()
        .w_full()
        .gap(4.0)
        .child(note("layouts.mostSpecificRuleWinsPreset"))
        .children(lines)
}

/// The picker: the standard controls and every layout this effect has, what to remember the choice
/// for, and the rules already saved.
pub fn build_layout_picker_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(node) = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&s.selected_node_id))
    else {
        return el();
    };
    let available = available_layouts_for_node(&s.client.ext.layout_library, node);
    let rules = stored_rules(s);
    let words = layout_match_text(&s.client, node);
    let choice = resolve_layout_choice(
        &s.client.ext.layout_library,
        &rules,
        node,
        &words,
        &s.client.active_preset_id,
    );
    let shown_id = choice.entry.map_or(STANDARD_LAYOUT_ID, |e| e.layout_id.as_str());
    let chosen_id = if s.layout_picker_selected_id.is_empty() {
        shown_id
    } else {
        s.layout_picker_selected_id.as_str()
    };
    let chosen = available.iter().find(|e| e.layout_id == chosen_id);
    let keys = lookup_keys_for_node(node);
    let own_rules: Vec<_> = rules
        .iter()
        .filter(|r| keys.iter().any(|k| k.eq_ignore_ascii_case(&r.lookup_key)))
        .collect();
    let on_layouts = s.layout_picker_tab == 0;
    let count = if own_rules.is_empty() {
        String::new()
    } else {
        format!(" ({})", own_rules.len())
    };
    let tab = |i: usize, key: &str, label: &str| {
        skinned_button(
            key,
            theme,
            &s.assets,
            if s.layout_picker_tab == i {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(label),
            None,
            24.0,
            10.0,
            false,
            move |s| s.layout_picker_tab = i,
        )
    };
    let header = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(tr("common.effectLayout"))
                        .font(theme.title_font(14.0))
                        .color(theme.modal_text()),
                )
                .child(
                    text(s.client.node_display_name(node))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.modal_text_muted())
                        .truncate(),
                ),
        )
        .child(
            skinned_button(
                "lp/close",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(24.0),
                24.0,
                12.0,
                false,
                |s| s.layout_picker_open = false,
            )
            .help(tr("common.close")),
        );
    let scroll = |key: &str, content: El| {
        col()
            .key(key)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(content)
    };
    let mut card = col()
        .key("lp/card")
        .w(s.fit_w(440.0))
        .h(s.fit_h(520.0))
        .padding(14.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(12.0, 32.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(tab(0, "lp/tab/layout", tr("common.layout")))
                .child(tab(1, "lp/tab/rules", &tr_args("layouts.rules", &[("count", &count)]))),
        );

    if on_layouts {
        let std_picked = chosen_id == STANDARD_LAYOUT_ID;
        let sliders = el().size(44.0, 28.0).center().child(icon_el(
            &s.assets,
            "ui-sliders",
            14.0,
            if std_picked {
                theme.accent()
            } else {
                theme.modal_text_secondary()
            },
        ));
        let mut list = col().w_full().gap(4.0).child(option_row(
            s,
            theme,
            STANDARD_LAYOUT_ID,
            tr("common.standardControls"),
            tr("layouts.autoGeneratedKnobsAndSwitches").to_string(),
            false,
            std_picked,
            sliders,
            Vec::new(),
        ));

        for entry in &available {
            list = list.child(layout_row(s, theme, node, entry, chosen_id == entry.layout_id));
        }

        if available.is_empty() {
            list = list.child(
                el().w_full().py(14.0).center().child(
                    text(tr("layouts.noCustomLayoutsForThis"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        }

        card = card
            .child(
                text(source_note(&choice))
                    .font(theme.ui_font(10.5, 400.0))
                    .color(theme.modal_text_muted())
                    .w_full()
                    .wrap(),
            )
            .child(scroll("lp/scroll", list))
            .child(scope_section(s, theme, &words));
    } else {
        card = card.child(scroll("lp/rules-scroll", rules_list(s, theme, &own_rules, &available)));
    }

    let mut footer = row().w_full().pt(4.0).gap(6.0).center_y();

    if s.client.ext.feature_enabled("effectLayouts") {
        let (kind, blend) = (node.node_type.clone(), node_blend_id(node));
        let name = tr_args("effects.custom", &[("node", &s.client.node_display_name(node))]);
        footer = footer
            .child(
                skinned_button(
                    "lp/design",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-edit"),
                    Some(tr("layouts.newLayout")),
                    None,
                    26.0,
                    10.5,
                    false,
                    move |s| {
                        s.layout_picker_open = false;
                        open_layout_designer_for(s, &kind, &blend, "", &name);
                    },
                )
                .help(tr("layouts.designANewLayoutFor")),
            )
            .child(skinned_button(
                "lp/import",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-folder"),
                Some(tr("common.import")),
                None,
                26.0,
                10.5,
                false,
                |s| {
                    // A new id, so an import never replaces a layout that is already there.
                    s.proto.import_effect_layout(&new_id("layout"));
                },
            ));
    }

    footer = footer.child(spacer());

    if on_layouts {
        let lookup_key = rule_key_for_node(node);
        let id = chosen.map_or(STANDARD_LAYOUT_ID, |e| e.layout_id.as_str()).to_string();
        let name = chosen
            .map_or(tr("common.standardControls"), |e| shown_name(e))
            .to_string();
        footer = footer.child(skinned_button(
            "lp/apply",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-check"),
            Some(tr("common.apply")),
            None,
            26.0,
            11.0,
            false,
            move |s| apply_choice(s, &lookup_key, &id, &name),
        ));
    }

    el().key("lp/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.layout_picker_open = false)
        .child(card.child(footer))
}
