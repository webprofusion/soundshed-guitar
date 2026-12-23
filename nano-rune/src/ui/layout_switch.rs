//! The effect panel's two layout buttons, back to the standard controls and to the picker, and the
//! stored rules behind both (`signalPath/layoutSwitch.ts`).

use crate::app_config;
use crate::app_state::AppState;
use crate::i18n::{tr, tr_args};
use crate::layout_rules::*;
use crate::layouts::{LayoutLibraryEntry, rule_key_for_node};
use crate::model::*;
use crate::text_field::TextEdit;
use crate::theme::Theme;
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button};
use rune::{El, row};

/// The rules as they are stored now.
pub fn stored_rules(s: &AppState) -> Vec<LayoutPreferenceRule> {
    parse_preference_rules(s.client.ext.app_settings.get(app_config::UI_EFFECT_LAYOUT_PREFERENCES))
}

pub fn store_rules(s: &mut AppState, rules: &[LayoutPreferenceRule]) {
    s.proto.set_app_setting(
        &mut s.client,
        app_config::UI_EFFECT_LAYOUT_PREFERENCES,
        rules_to_json(rules),
    );
}

/// The rule that shows the standard controls in place of what `choice` shows. It has the scope of
/// the rule that chose the layout, as a wider one would lose to it. None when no layout shows.
fn standard_controls_rule(choice: &LayoutChoice, lookup_key: &str) -> Option<LayoutPreferenceRule> {
    choice.entry?;
    let mut rule = LayoutPreferenceRule::new(lookup_key, "effectType", STANDARD_LAYOUT_ID);

    if let Some(decided) = choice.rule {
        rule.scope = decided.scope.clone();
        rule.keyword = decided.keyword.clone();
        rule.preset_id = decided.preset_id.clone();
        rule.preset_name = decided.preset_name.clone();
    }

    Some(rule)
}

/// The header's two buttons: back to the standard controls, and the picker.
pub fn layout_switch(s: &AppState, node: &GraphNode, active: Option<&LayoutLibraryEntry>, theme: &Theme) -> El {
    let custom = active.is_some();
    let look = |on: bool, off: ButtonLook| if on { ButtonLook::Active } else { off };
    let label = tr_args(
        "layouts.effectLayout",
        &[(
            "usingCustomLayout",
            &tr(if custom {
                "layouts.customLayoutLower"
            } else {
                "layouts.standardControlsLower"
            }),
        )],
    );
    let (std_node, pick_node) = (node.clone(), node.clone());
    row()
        .gap(6.0)
        .center_y()
        .child(
            skinned_button(
                "eff/layout-std",
                theme,
                &s.assets,
                look(!custom, ButtonLook::Tool),
                Some("ui-sliders"),
                None,
                Some(26.0),
                26.0,
                13.0,
                false,
                move |s| {
                    let rules = stored_rules(s);
                    let words = layout_match_text(&s.client, &std_node);
                    let choice = resolve_layout_choice(
                        &s.client.ext.layout_library,
                        &rules,
                        &std_node,
                        &words,
                        &s.client.active_preset_id,
                    );

                    if let Some(rule) = standard_controls_rule(&choice, &rule_key_for_node(&std_node)) {
                        store_rules(s, &with_rule(rules, rule));
                    }
                },
            )
            .help(tr(if custom {
                "layouts.showTheStandardControls"
            } else {
                "layouts.showingTheStandardControls"
            })),
        )
        .child(
            skinned_button(
                "eff/layout-pick",
                theme,
                &s.assets,
                look(s.layout_picker_open || custom, ButtonLook::Tool),
                Some("ui-layout"),
                None,
                Some(38.0),
                26.0,
                13.0,
                false,
                move |s| {
                    let open = !s.layout_picker_open;
                    s.close_all_popovers();

                    if open {
                        let words = layout_match_text(&s.client, &pick_node);
                        let keyword = suggest_layout_keywords(&words).into_iter().next().unwrap_or_default();
                        s.layout_picker_tab = 0;
                        s.layout_picker_selected_id.clear();
                        s.layout_picker_scope = "effectType".to_string();
                        s.layout_picker_keyword = TextEdit::new(&keyword);
                    }

                    s.layout_picker_open = open;
                },
            )
            .gap(2.0)
            .child(icon_el(&s.assets, "ui-caret", 9.0, theme.text_muted()))
            .help(tr_args("layouts.chooseLayout", &[("label", &label)])),
        )
}

/// A layout's name, or what to call one without.
pub fn shown_name(entry: &LayoutLibraryEntry) -> &str {
    if entry.layout.name.is_empty() {
        tr("layouts.unnamedLayout")
    } else {
        &entry.layout.name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_controls_are_set_where_the_layout_was_chosen() {
        let entry = LayoutLibraryEntry::default();
        let pinned = LayoutPreferenceRule {
            preset_id: "p1".into(),
            preset_name: "Lead".into(),
            ..LayoutPreferenceRule::new("amp", "preset", "x")
        };
        let mut choice = LayoutChoice {
            source: LayoutSource::Preset,
            rule: Some(&pinned),
            entry: Some(&entry),
        };
        let rule = standard_controls_rule(&choice, "amp").unwrap();
        assert_eq!(
            (rule.scope.as_str(), rule.preset_id.as_str(), rule.layout_id.as_str()),
            ("preset", "p1", STANDARD_LAYOUT_ID)
        );
        assert_eq!(with_rule(vec![pinned.clone()], rule).len(), 1);

        choice.rule = None;
        assert_eq!(standard_controls_rule(&choice, "amp").unwrap().scope, "effectType");
        choice.entry = None;
        assert!(standard_controls_rule(&choice, "amp").is_none());
    }
}
