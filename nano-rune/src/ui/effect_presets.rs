//! The Presets flyout in the effect's header (`signalPath/effectPresets.ts`): settings saved for
//! this kind of effect, and those it comes with.

use crate::app_state::{AppState, ConfirmAction, DropdownItem};
use crate::i18n::{tr, tr_args};
use crate::model::*;
use crate::text_field::TextEdit;
use crate::theme::{Theme, argb};
use crate::ui::widgets::{ButtonLook, dropdown, skinned_button};
use rune::{El, col, el, row, text_input};

const FLYOUT_WIDTH: f32 = 260.0;

/// What the flyout's list shows as chosen, from when it opens.
#[derive(Clone, Debug, Default)]
pub struct EffectPresetPick {
    /// The id of the preset picked last.
    pub id: String,
    /// A name just saved, which is picked once the engine has listed it.
    pub saved_name: Option<String>,
}

fn is_user_preset(p: &EffectPresetInfo) -> bool {
    matches!(p.source.as_str(), "custom" | "user")
}

/// The presets the flyout lists: those that come with the app in name order, then the user's own.
fn listed_presets(presets: &[EffectPresetInfo]) -> (Vec<&EffectPresetInfo>, Vec<&EffectPresetInfo>) {
    let (user, mut factory): (Vec<_>, Vec<_>) = presets.iter().partition(|p| is_user_preset(p));
    factory.sort_by(|a, b| crate::name_order::compare_names(&a.name, &b.name));
    (factory, user)
}

/// The preset the list shows as chosen, if it is still there.
fn picked<'a>(presets: &'a [EffectPresetInfo], pick: &EffectPresetPick) -> Option<&'a EffectPresetInfo> {
    let saved = pick
        .saved_name
        .as_ref()
        .and_then(|name| presets.iter().find(|p| is_user_preset(p) && &p.name == name));
    saved.or_else(|| presets.iter().find(|p| !p.id.is_empty() && p.id == pick.id))
}

fn apply_preset(s: &mut AppState, node_id: &str, effect_type: &str, preset: &EffectPresetInfo, known: &[String]) {
    s.effect_preset_pick = EffectPresetPick {
        id: preset.id.clone(),
        saved_name: None,
    };

    // User and factory-pack presets are applied by the engine, which holds what they restore
    // (models, IRs, hosted plugin state).
    if is_user_preset(preset) || preset.source == "factoryPack" {
        s.proto.apply_effect_preset(node_id, effect_type, &preset.id);
    } else {
        // parameterOrder's keys first, then the rest; keys the effect no longer declares are
        // skipped.
        let rest = preset.parameters.keys().filter(|k| !preset.parameter_order.contains(k));

        for k in preset.parameter_order.iter().chain(rest) {
            if let Some(&v) = preset.parameters.get(k)
                && v.is_finite()
                && known.contains(k)
            {
                s.proto.set_node_param(&mut s.client, node_id, k, v);
            }
        }
    }

    s.request_response_if_needed();
}

fn save_preset(s: &mut AppState, node_id: &str, effect_type: &str, user_names: &[String]) {
    let name = s.effect_preset_save_name.text.trim().to_string();

    if name.is_empty() {
        s.client.set_toast(format!(
            "{}: {}",
            tr("common.nameRequired"),
            tr("presets.enterANameForThis")
        ));
        return;
    }

    s.effect_preset_pick.saved_name = Some(name.clone());

    if user_names.contains(&name) {
        s.ask_confirm(
            tr("presets.overwritePreset"),
            tr_args("presets.replaceTheSavedSettingsNamed", &[("name", &name)]),
            tr("common.replace2"),
            ConfirmAction::OverwriteEffectPreset(effect_type.to_string(), name, node_id.to_string()),
        );
        return;
    }

    s.proto.save_effect_preset(&s.client, effect_type, &name, node_id);
    s.client
        .set_toast(format!("{}: {name}", tr("presets.effectPresetSaved")));
    s.effect_preset_save_name = TextEdit::new("");
}

/// The selected node's kind of effect and its presets; the chain's input and output have some too.
fn selected_effect(s: &AppState) -> Option<(String, EffectTypeInfo)> {
    let node_id = s.selected_node_id.as_str();

    let boundary = match node_id {
        INPUT_NODE_ID => Some("input"),
        OUTPUT_NODE_ID => Some("output"),
        _ => None,
    };

    if let Some(node_type) = boundary {
        return Some((node_type.to_string(), s.client.boundary_effect_info(node_type)));
    }

    let node = s.client.active_preset.as_ref()?.graph.find_node(node_id)?;
    let info = s.client.find_effect_type(&node.node_type)?;
    Some((canonical_effect_type(&node.node_type).to_string(), info.clone()))
}

fn preset_list(s: &AppState, node_id: &str, effect_type: &str, info: &EffectTypeInfo, theme: &Theme) -> El {
    let chosen = picked(&info.presets, &s.effect_preset_pick);
    let (factory, user) = listed_presets(&info.presets);
    let mut items = Vec::new();
    let mut targets = Vec::new();

    for (title, presets) in [("common.factory", factory), ("presets.myPresets", user)] {
        if presets.is_empty() {
            continue;
        }

        items.push(DropdownItem::header(tr(title)));
        targets.push(None);

        for p in presets {
            let selected = chosen.is_some_and(|c| c.id == p.id && c.source == p.source);
            items.push(DropdownItem::new(p.name.as_str(), selected));
            targets.push(Some(p.clone()));
        }
    }

    let (nid, et) = (node_id.to_string(), effect_type.to_string());
    let known: Vec<String> = info.parameters.iter().map(|p| p.key.clone()).collect();
    dropdown(
        "ep/pick",
        s,
        theme,
        chosen.map_or(tr("presets.selectAPreset"), |p| p.name.as_str()),
        None,
        28.0,
        items,
        move |s, idx| {
            if let Some(Some(preset)) = targets.get(idx) {
                apply_preset(s, &nid, &et, preset, &known);
            }
        },
    )
    .help(tr("presets.loadAPresetForThis"))
    .w_full()
    .label(tr("presets.loadAPresetForThis"))
}

pub fn build_effect_presets_overlay(s: &AppState, theme: &Theme) -> El {
    let Some((effect_type, info)) = selected_effect(s) else {
        return el();
    };
    let node_id = s.selected_node_id.clone();
    let user_names: Vec<String> = info
        .presets
        .iter()
        .filter(|p| is_user_preset(p))
        .map(|p| p.name.clone())
        .collect();
    let has_user = !user_names.is_empty();
    let has_any = !info.presets.is_empty();

    let submit = {
        let (nid, et, names) = (node_id.clone(), effect_type.clone(), user_names.clone());
        move |s: &mut AppState, _tx: &mut rune::Tx| save_preset(s, &nid, &et, &names)
    };
    let name_row = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.effect_preset_save_name, theme.ui_font(12.0, 400.0))
                        .key("ep/name")
                        .single_line()
                        .label(tr("presets.nameForTheSavedEffect"))
                        .help(tr("presets.nameForTheSavedEffect"))
                        .placeholder(tr("presets.saveCurrentAs"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.effect_preset_save_name)
                        .on_submit(submit),
                ),
        )
        .child(skinned_button(
            "ep/save",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.save")),
            None,
            28.0,
            12.0,
            false,
            {
                let (nid, et) = (node_id.clone(), effect_type.clone());
                move |s| save_preset(s, &nid, &et, &user_names)
            },
        ));

    // Only the user's own can be deleted.
    let doomed = picked(&info.presets, &s.effect_preset_pick)
        .filter(|p| is_user_preset(p))
        .cloned();
    let delete = has_user.then(|| {
        let et = effect_type.clone();
        skinned_button(
            "ep/delete",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("presets.deleteSelected")),
            None,
            28.0,
            12.0,
            doomed.is_none(),
            move |s| {
                if let Some(p) = &doomed {
                    s.ask_confirm(
                        tr("common.deletePreset"),
                        tr_args("presets.deleteTheSavedSettingsNamed", &[("name", &p.name)]),
                        tr("common.delete"),
                        ConfirmAction::DeleteEffectPreset(et.clone(), p.id.clone()),
                    );
                }
            },
        )
        .w_full()
    });

    let rows = 1 + usize::from(has_any) + usize::from(has_user);
    let height = rows as f32 * 36.0 + 12.0;
    let width = s.fit_w(FLYOUT_WIDTH);
    let card = col()
        .key("ep-menu/card")
        .w(width)
        .padding(10.0)
        .gap(8.0)
        .radius(theme.corner(10.0))
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .label(tr("common.effectPresets"))
        .on_press(|_: &mut AppState| {})
        .children(has_any.then(|| preset_list(s, &node_id, &effect_type, &info, theme)))
        .child(name_row)
        .children(delete);

    // Under the Presets button, or over it where there is no room under it.
    let (x, y) = match s.anchor_rects.get("eff/presets") {
        Some(&[ax, ay, aw, ah]) => {
            let under = ay + ah + 6.0;
            let fits = under + height <= s.bottom_edge() - 8.0;
            (ax + aw - width, if fits { under } else { ay - height - 6.0 })
        }
        None => ((s.viewport[0] - width) * 0.5, 160.0),
    };

    el().key("ep-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.effect_presets_menu_open = false)
        .child(card.absolute(x.clamp(8.0, (s.right_edge() - width - 8.0).max(8.0)), y.max(8.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset(id: &str, name: &str, source: &str) -> EffectPresetInfo {
        EffectPresetInfo {
            id: id.to_string(),
            name: name.to_string(),
            source: source.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn the_app_s_presets_come_first_in_name_order() {
        let all = [
            preset("u", "Mine", "custom"),
            preset("b10", "Band 10", "factory"),
            preset("b2", "band 2", "factoryPack"),
        ];
        let (factory, user) = listed_presets(&all);
        let ids: Vec<_> = factory.iter().chain(&user).map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["b2", "b10", "u"]);
    }

    #[test]
    fn a_saved_preset_is_picked_once_it_is_listed() {
        let mut pick = EffectPresetPick {
            id: "a".to_string(),
            saved_name: Some("New".to_string()),
        };
        let mut all = vec![preset("a", "A", "factory")];
        assert_eq!(picked(&all, &pick).map(|p| p.id.as_str()), Some("a"));
        all.push(preset("n", "New", "custom"));
        assert_eq!(picked(&all, &pick).map(|p| p.id.as_str()), Some("n"));

        // One that is gone leaves nothing picked.
        pick = EffectPresetPick {
            id: "gone".to_string(),
            saved_name: None,
        };
        assert!(picked(&all, &pick).is_none());
    }
}
