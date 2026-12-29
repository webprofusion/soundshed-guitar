//! The effect panel's layout button and its menu, the standard controls, the custom layout or the
//! picker, and the stored rules behind them (`signalPath/layoutSwitch.ts`).

use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, DropdownItem, DropdownMenu};
use crate::i18n::{tr, tr_args};
use crate::layout_rules::*;
use crate::layouts::{LayoutLibraryEntry, rule_key_for_node};
use crate::model::*;
use crate::text_field::TextEdit;
use crate::theme::Theme;
use crate::ui::widgets::{ButtonLook, icon_el, record_anchor, skinned_button};
use rune::El;

const BUTTON: &str = "eff/layout";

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

/// The rule that shows `layout_id` in place of what `choice` shows. It has the scope of the rule
/// that decided that, as a wider one would lose to it. None when it would change nothing: from the
/// standard controls to themselves, or from one custom layout to another.
fn rule_in_place(choice: &LayoutChoice, lookup_key: &str, layout_id: &str) -> Option<LayoutPreferenceRule> {
    if (layout_id == STANDARD_LAYOUT_ID) == choice.entry.is_none() {
        return None;
    }

    Some(match choice.rule {
        Some(decided) => decided.in_place(lookup_key, layout_id),
        None => LayoutPreferenceRule::new(lookup_key, "effectType", layout_id),
    })
}

/// Makes the effect the designer was opened from show the layout just saved there.
pub fn show_saved_layout(s: &mut AppState, layout_id: &str) {
    let Some((node, preset)) = &s.layout_designer.shown_on else {
        return;
    };
    let rules = stored_rules(s);
    let words = layout_match_text(&s.client, node);

    if let Some(rule) = rule_for_saved(&rules, node, &words, preset, layout_id) {
        store_rules(s, &with_rule(rules, rule));
    }
}

/// Asks before a layout is deleted, saying how many saved choices go with it.
pub fn ask_delete_layout(s: &mut AppState, effect_type: &str, layout_id: &str, blend_id: &str, name: &str) {
    let question = match choices_of(s, layout_id) {
        0 => tr_args("common.deleteLayoutThisCannotBe", &[("name", &name)]),
        count => tr_args("layouts.savedChoicesGoWithIt", &[("name", &name), ("count", &count)]),
    };

    s.ask_confirm(
        tr("common.deleteLayout"),
        question,
        tr("common.delete"),
        ConfirmAction::DeleteLayout(effect_type.into(), layout_id.into(), blend_id.into()),
    );
}

/// How many saved choices name a layout.
fn choices_of(s: &AppState, layout_id: &str) -> usize {
    stored_rules(s).iter().filter(|r| r.layout_id == layout_id).count()
}

/// Drops the rules that name a layout that has been deleted.
pub fn forget_layout(s: &mut AppState, layout_id: &str) {
    let mut rules = stored_rules(s);
    let before = rules.len();
    rules.retain(|r| r.layout_id != layout_id);

    if rules.len() != before {
        store_rules(s, &rules);
    }
}

/// Shows the standard controls, or the custom layout the menu names.
fn show(s: &mut AppState, node: &GraphNode, custom: bool) {
    let rules = stored_rules(s);
    let words = layout_match_text(&s.client, node);
    let (lib, preset) = (&s.client.ext.layout_library, &s.client.active_preset_id);
    let id = if custom {
        custom_layout_for(lib, &rules, node, &words, preset).map(|e| e.layout_id.as_str())
    } else {
        Some(STANDARD_LAYOUT_ID)
    };
    let choice = resolve_layout_choice(lib, &rules, node, &words, preset);

    if let Some(rule) = id.and_then(|id| rule_in_place(&choice, &rule_key_for_node(node), id)) {
        store_rules(s, &with_rule(rules, rule));
    }
}

fn open_picker(s: &mut AppState, node: &GraphNode) {
    s.close_all_popovers();
    let words = layout_match_text(&s.client, node);
    let keyword = suggest_layout_keywords(&words).into_iter().next().unwrap_or_default();
    s.layout_picker_tab = 0;
    s.layout_picker_selected_id.clear();
    s.layout_picker_scope = "effectType".to_string();
    s.layout_picker_keyword = TextEdit::new(&keyword);
    s.layout_picker_open = true;
}

/// The menu's rows: the two presentations, the one on screen ticked, and the picker.
fn menu_items(s: &AppState, node: &GraphNode) -> Vec<DropdownItem> {
    let rules = stored_rules(s);
    let words = layout_match_text(&s.client, node);
    let (lib, preset) = (&s.client.ext.layout_library, &s.client.active_preset_id);
    let using = resolve_layout_choice(lib, &rules, node, &words, preset).entry.is_some();
    let custom = custom_layout_for(lib, &rules, node, &words, preset);
    let mut layout = DropdownItem::new(tr("common.customLayout"), using).disabled(custom.is_none());
    layout.subtitle = custom.map(|e| shown_name(e).to_string());
    vec![
        DropdownItem::new(tr("common.standardControls"), !using),
        layout,
        DropdownItem::new(tr("common.choose2"), false),
    ]
}

fn open_menu(s: &mut AppState, node: &GraphNode) {
    if s.dropdown.take().is_some_and(|d| d.key == BUTTON) {
        return;
    }

    let items = menu_items(s, node);
    let node = node.clone();
    s.dropdown = Some(DropdownMenu {
        key: BUTTON.to_string(),
        anchor: s.anchor_rects.get(BUTTON).copied().unwrap_or_default(),
        highlighted: DropdownMenu::initial_highlight(&items),
        items,
        on_pick: std::rc::Rc::new(move |s: &mut AppState, at: usize| match at {
            0 | 1 => show(s, &node, at == 1),
            _ => open_picker(s, &node),
        }),
    });
}

/// The header's button: the icon of what is showing, opening the menu.
pub fn layout_switch(s: &AppState, node: &GraphNode, active: Option<&LayoutLibraryEntry>, theme: &Theme) -> El {
    let (icon, shows) = if active.is_some() {
        ("ui-layout", tr("layouts.customLayoutLower"))
    } else {
        ("ui-sliders", tr("layouts.standardControlsLower"))
    };
    let open = s.dropdown.as_ref().is_some_and(|d| d.key == BUTTON);
    let node = node.clone();
    record_anchor(
        skinned_button(
            BUTTON,
            theme,
            &s.assets,
            if open { ButtonLook::Active } else { ButtonLook::Tool },
            Some(icon),
            None,
            Some(38.0),
            26.0,
            13.0,
            false,
            move |s| open_menu(s, &node),
        )
        .gap(2.0)
        .child(icon_el(&s.assets, "ui-caret", 9.0, theme.text_muted()))
        .help(tr_args("layouts.effectLayout", &[("usingCustomLayout", &shows)])),
        BUTTON,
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
    fn a_choice_is_set_where_the_one_before_it_was() {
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
        let rule = rule_in_place(&choice, "amp", STANDARD_LAYOUT_ID).unwrap();
        assert_eq!(
            (rule.scope.as_str(), rule.preset_id.as_str(), rule.layout_id.as_str()),
            ("preset", "p1", STANDARD_LAYOUT_ID)
        );
        assert_eq!(with_rule(vec![pinned.clone()], rule).len(), 1);

        // One layout for another is the picker's to choose.
        assert!(rule_in_place(&choice, "amp", "y").is_none());

        choice.entry = None;
        assert!(rule_in_place(&choice, "amp", STANDARD_LAYOUT_ID).is_none());
        let back = rule_in_place(&choice, "amp", "x").unwrap();
        assert_eq!((back.scope.as_str(), back.layout_id.as_str()), ("preset", "x"));

        choice.rule = None;
        assert_eq!(rule_in_place(&choice, "amp", "x").unwrap().scope, "effectType");
    }
}
