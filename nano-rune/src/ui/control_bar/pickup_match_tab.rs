use super::*;
use crate::model::{
    EffectParamInfo, EffectTypeInfo, GraphNode, format_param_value, is_param_visible, norm_from_value, value_from_norm,
};
use crate::ui::custom_effects::{design_summary, is_custom_side, is_pickup_design_param, pickup_design_params};
use crate::ui::plots::{plot_card, range_text, response_shape};
use crate::ui::widgets::{dropdown, inline_knob_row, typed_param_value};
use std::collections::BTreeMap;

/// The plot's range either way, in dB.
const CURVE_RANGE_DB: f64 = 24.0;

/// Sets one of Pickup Match's parameters, by the engine's name for it.
fn set_pickup_param(s: &mut AppState, key: &str, value: f64) {
    s.client.global_chain.pickup_params.insert(key.to_string(), value);
    s.proto.set_global_chain_param(&format!("pickup.{key}"), json!(value));
    s.request_pickup_response_if_needed();
}

/// The settings a guitar is saved with: every parameter the effect has, and no other.
fn guitar_settings(info: &EffectTypeInfo, node: &GraphNode) -> BTreeMap<String, f64> {
    info.parameters
        .iter()
        .map(|p| (p.key.clone(), node.param(&p.key, p.default_value)))
        .collect()
}

/// What loading a saved guitar sets: its settings that the effect has.
fn guitar_changes(info: &EffectTypeInfo, saved: &BTreeMap<String, f64>) -> Vec<(String, f64)> {
    info.parameters
        .iter()
        .filter_map(|p| saved.get(&p.key).map(|v| (p.key.clone(), *v)))
        .collect()
}

/// The parameters with a row of their own, the main ones or the advanced: not the two pickups, which
/// have their steppers, nor a custom pickup's design.
fn row_params<'a>(info: &'a EffectTypeInfo, node: &GraphNode, advanced: bool) -> Vec<&'a EffectParamInfo> {
    info.parameters
        .iter()
        .filter(|p| p.advanced == advanced && !matches!(p.key.as_str(), "source" | "target"))
        .filter(|p| !is_pickup_design_param(&p.key) && is_param_visible(p, node, Some(info)))
        .collect()
}

/// The choice a value of a list parameter is on.
fn choice_of(p: &EffectParamInfo, value: f64) -> usize {
    let step = if p.step > 0.0 { p.step } else { 1.0 };
    let index = ((value - p.min_value) / step).round().max(0.0) as usize;
    index.min(p.labels.len().saturating_sub(1))
}

fn choice_value(p: &EffectParamInfo, index: usize) -> f64 {
    let step = if p.step > 0.0 { p.step } else { 1.0 };
    p.min_value + index as f64 * step
}

/// One of the two pickups: its name between the arrows that step through the list.
fn pickup_stepper(s: &AppState, theme: &Theme, node: &GraphNode, p: &EffectParamInfo, label: &str) -> El {
    let count = p.labels.len().max(1);
    let at = choice_of(p, node.param(&p.key, p.default_value));
    let arrow = |key: &str, sign: &str, to: usize| {
        let (param, value) = (p.key.clone(), choice_value(p, to));
        skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(sign),
            Some(24.0),
            24.0,
            10.0,
            false,
            move |s| set_pickup_param(s, &param, value),
        )
    };
    row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            text(label)
                .font(theme.ui_font(10.5, 600.0))
                .color(theme.modal_text_muted())
                .w(48.0),
        )
        .child(arrow(&format!("il/pm/{}-prev", p.key), "<", (at + count - 1) % count))
        .child(
            text(p.labels.get(at).map_or("", String::as_str))
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.modal_text())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(arrow(&format!("il/pm/{}-next", p.key), ">", (at + 1) % count))
}

/// Any other parameter: a list, or a knob with its value.
fn param_row(s: &AppState, theme: &Theme, node: &GraphNode, p: &EffectParamInfo) -> El {
    let value = node.param(&p.key, p.default_value);
    let key = format!("il/pm/{}", p.key);

    if !p.labels.is_empty() {
        let at = choice_of(p, value);
        let items = p
            .labels
            .iter()
            .enumerate()
            .map(|(i, label)| DropdownItem::new(label.as_str(), i == at))
            .collect();
        let param = p.clone();
        return row()
            .w_full()
            .h(26.0)
            .gap(8.0)
            .center_y()
            .child(
                text(p.name.as_str())
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.modal_text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(
                dropdown(
                    &key,
                    s,
                    theme,
                    &p.labels[at],
                    Some(150.0),
                    24.0,
                    items,
                    move |s, pick| {
                        set_pickup_param(s, &param.key, choice_value(&param, pick));
                    },
                )
                .help(p.name.as_str()),
            );
    }

    let (turned, typed) = (p.clone(), p.clone());
    inline_knob_row(
        s,
        &key,
        theme,
        24.0,
        norm_from_value(p, value) as f32,
        norm_from_value(p, p.default_value) as f32,
        &p.name,
        &format_param_value(p, value),
        typed_param_value(p, value),
        move |s, norm| set_pickup_param(s, &turned.key, value_from_norm(&turned, f64::from(norm))),
        move |s, v| set_pickup_param(s, &typed.key, v.clamp(typed.min_value, typed.max_value)),
    )
}

/// A ruled-off heading over some of the rows.
fn section(theme: &Theme, title: &str) -> El {
    col()
        .w_full()
        .gap(5.0)
        .pt(4.0)
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(
            text(title.to_uppercase())
                .font(theme.ui_font(11.0, 700.0).tracking(0.8))
                .color(theme.modal_text_muted()),
        )
}

/// What the conversion does at each frequency, as the engine works it out.
fn conversion_curve(s: &AppState, theme: &Theme) -> El {
    const SIZE: [f32; 2] = [292.0, 84.0];
    let curve = s.client.pickup_response.as_ref().map(|(curve, _)| curve);
    let (freqs, mags) = curve.map_or((&[][..], &[][..]), |c| (&c.freqs_hz[..], &c.mags_db[..]));
    let shape = response_shape(theme, SIZE, (-CURVE_RANGE_DB, CURVE_RANGE_DB), freqs, mags, None);
    let range = tr_args("pickup.db", &[("max", &CURVE_RANGE_DB)]);
    plot_card(
        theme,
        tr("common.pickupConversion"),
        Some(range_text(theme, &range)),
        canvas(shape).w_full().h(SIZE[1]),
    )
}

pub(super) fn append_pickup_match_tab(
    s: &AppState,
    theme: &Theme,
    gc: &crate::model::GlobalChainConfig,
    mut card: El,
) -> El {
    let Some(pm_info) = s.client.find_effect_type(crate::model_ext::GUID_PICKUP_MATCH) else {
        return card.child(
            text(tr("pickup.pickupMatchIsNotAvailable"))
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.modal_text_secondary())
                .wrap(),
        );
    };
    let node = gc.pickup_node();
    card = card.child(
        row()
            .w_full()
            .center_y()
            .child(
                text(tr("app.globalPickupMatch"))
                    .font(theme.ui_font(11.5, 600.0))
                    .color(theme.modal_text()),
            )
            .child(spacer())
            .child(
                toggle_switch("il/pm/on", theme, gc.pickup_enabled, true, |s| {
                    let next = !s.client.global_chain.pickup_enabled;
                    s.client.global_chain.pickup_enabled = next;
                    s.proto.set_global_chain_param("pickup.enabled", json!(next));
                })
                .help(tr("app.globalPickupMatch")),
            ),
    );

    for (key, label) in [("source", tr("common.source")), ("target", tr("common.target"))] {
        card = card.children(
            pm_info
                .find_param(key)
                .map(|p| pickup_stepper(s, theme, &node, p, label)),
        );
    }

    card = card.child(conversion_curve(s, theme));
    let rows = |params: Vec<&EffectParamInfo>| -> Vec<El> {
        params.into_iter().map(|p| param_row(s, theme, &node, p)).collect()
    };
    card = card.child(
        col()
            .w_full()
            .gap(6.0)
            .children(rows(row_params(pm_info, &node, false))),
    );

    // The design of each side that is set to a pickup of the player's own.
    for side in ["source", "target"] {
        let params = pickup_design_params(pm_info, side);

        if params.is_empty() || !is_custom_side(&node, pm_info, side) {
            continue;
        }

        let built = s
            .client
            .pickup_response
            .as_ref()
            .and_then(|(_, summary)| design_summary(summary, side));
        card = card.child(
            section(theme, &params[0].group)
                .children(rows(params))
                .children(built.map(|line| {
                    text(line)
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.modal_text_secondary())
                        .w_full()
                        .wrap()
                })),
        );
    }

    let advanced = row_params(pm_info, &node, true);

    if !advanced.is_empty() {
        card = card.child(section(theme, tr("common.advanced")).children(rows(advanced)));
    }

    // My Guitars (saved Pickup Match user effect presets — matches pickupMatchGlobal.ts)
    let saved_guitars: Vec<_> = pm_info
        .presets
        .iter()
        .filter(|p| p.source == "user" || p.source == "custom")
        .collect();
    let mut guitar_sec = section(theme, tr("common.myGuitars"));

    for g in saved_guitars {
        let changes = guitar_changes(pm_info, &g.parameters);
        let g_id = g.id.clone();
        let g_name = g.name.clone();
        let g_name_del = g.name.clone();
        guitar_sec = guitar_sec.child(
            row()
                .key(format!("il/pm/g/{}", g.id))
                .w_full()
                .px(8.0)
                .py(4.0)
                .gap(6.0)
                .center_y()
                .radius(5.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    for (key, value) in &changes {
                        set_pickup_param(s, key, *value);
                    }

                    s.client.set_toast(tr_args("app.loadedGuitar", &[("gName", &g_name)]));
                })
                .child(
                    text(g.name.as_str())
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.modal_text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(skinned_button(
                    &format!("il/pm/gdel/{}", g.id),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-trash"),
                    None,
                    Some(20.0),
                    20.0,
                    10.0,
                    false,
                    move |s| {
                        s.ask_confirm(
                            tr("app.deleteSavedGuitar"),
                            tr_args("common.deleteLayoutThisCannotBe", &[("name", &g_name_del)]),
                            tr("common.delete"),
                            crate::app_state::ConfirmAction::DeleteEffectPreset(
                                crate::model_ext::GUID_PICKUP_MATCH.to_string(),
                                g_id.clone(),
                            ),
                        );
                    },
                )),
        );
    }

    guitar_sec = guitar_sec.child(
        row()
            .w_full()
            .gap(5.0)
            .center_y()
            .child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .h(26.0)
                    .px(7.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.pickup_guitar_name, theme.ui_font(10.5, 400.0))
                            .single_line()
                            .label(tr("app.guitarName"))
                            .help(tr("app.guitarName"))
                            .placeholder(tr("pickup.guitarNameEGMy"), theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.pickup_guitar_name),
                    ),
            )
            .child(skinned_button(
                "il/pm/gsave",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.save")),
                None,
                26.0,
                10.0,
                s.pickup_guitar_name.text.trim().is_empty(),
                |s| {
                    let name = s.pickup_guitar_name.text.trim().to_string();
                    let settings = |s: &AppState| {
                        let info = s.client.find_effect_type(crate::model_ext::GUID_PICKUP_MATCH);
                        info.map_or_else(BTreeMap::new, |info| {
                            guitar_settings(info, &s.client.global_chain.pickup_node())
                        })
                    };

                    if !name.is_empty() {
                        s.proto.send(
                            "saveEffectPreset",
                            json!({
                                "effectType": crate::model_ext::GUID_PICKUP_MATCH,
                                "name": name,
                                "parameters": settings(s),
                            }),
                        );
                        s.pickup_guitar_name = crate::text_field::TextEdit::new("");
                        s.client.set_toast(tr_args("app.savedGuitar", &[("name", &name)]));
                    }
                },
            )),
    );
    card = card.child(guitar_sec);

    card
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effect() -> EffectTypeInfo {
        let param = |key: &str, advanced: bool, labels: &[&str]| EffectParamInfo {
            key: key.to_string(),
            max_value: 3.0,
            default_value: 1.0,
            advanced,
            labels: labels.iter().map(|l| l.to_string()).collect(),
            ..Default::default()
        };
        EffectTypeInfo {
            parameters: vec![
                param("source", false, &["A", "B"]),
                param("target", false, &["A", "B"]),
                param("amount", false, &[]),
                param("sourceGauge", true, &["41", "42"]),
                param("maxBoost", true, &[]),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn every_setting_has_a_row_but_the_pickups_and_their_designs() {
        let (info, node) = (effect(), GraphNode::default());
        let keys = |advanced| -> Vec<String> {
            let params = row_params(&info, &node, advanced);
            params.iter().map(|p| p.key.clone()).collect()
        };
        assert_eq!(keys(false), ["amount"]);
        assert_eq!(keys(true), ["maxBoost"]);
    }

    #[test]
    fn a_guitar_holds_only_what_the_effect_has() {
        let info = effect();
        let old = BTreeMap::from([("mix".to_string(), 0.4), ("amount".to_string(), 2.0)]);
        assert_eq!(guitar_changes(&info, &old), [("amount".to_string(), 2.0)]);
        let node = GraphNode {
            params: old,
            ..Default::default()
        };
        let saved = guitar_settings(&info, &node);
        assert_eq!(saved.len(), info.parameters.len());
        assert_eq!((saved["amount"], saved["maxBoost"]), (2.0, 1.0));
    }

    #[test]
    fn a_list_s_value_goes_to_its_choice_and_back() {
        let gauge = EffectParamInfo {
            min_value: 41.0,
            max_value: 44.0,
            step: 1.0,
            labels: ["41", "42", "43", "44"].map(String::from).to_vec(),
            ..Default::default()
        };
        assert_eq!(choice_of(&gauge, 42.0), 1);
        assert_eq!(choice_value(&gauge, 1), 42.0);
        assert_eq!(choice_of(&gauge, 99.0), 3);
    }
}
