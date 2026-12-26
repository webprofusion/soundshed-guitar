//! The composite editor's lists: a row for each exposed parameter and resource, and everything in
//! the chain that can be exposed with one press.

use super::composite_run::*;
use super::*;
use crate::app_state::DropdownItem;
use crate::model::EffectParamInfo;
use crate::ui::widgets::{dropdown, parse_typed_number};

const ROW_H: f32 = 24.0;
const CURVES: [(&str, &str); 3] = [
    ("linear", "composites.linear"),
    ("log", "composites.log"),
    ("exp", "composites.exp"),
];

fn frame(theme: &Theme, key: String) -> El {
    row()
        .key(key)
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(6.0)
        .radius(6.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, theme.modal_border())
}

fn small_button(
    s: &AppState,
    theme: &Theme,
    key: String,
    (icon, glyph): (Option<&str>, Option<&str>),
    words: &str,
    off: bool,
    press: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        &key,
        theme,
        &s.assets,
        ButtonLook::Tool,
        icon,
        glyph,
        Some(22.0),
        ROW_H,
        10.0,
        off,
        press,
    )
    .label(words)
    .help(words)
}

fn missing_node(theme: &Theme) -> El {
    el().h(ROW_H).px(6.0).center().child(
        text(tr("composites.missingNode"))
            .font(theme.ui_font(11.0, 700.0))
            .color(theme.error())
            .help(tr("composites.targetNodeWasRemoved")),
    )
}

/// A choice in a row; `pick` gets the chosen value.
#[allow(clippy::too_many_arguments)]
fn select(
    s: &AppState,
    theme: &Theme,
    key: String,
    help: &str,
    w: f32,
    choices: Vec<(String, String)>,
    now: &str,
    pick: impl Fn(&mut AppState, &str) + 'static,
) -> El {
    let shown = choices
        .iter()
        .find(|c| c.0 == now)
        .map_or(now, |c| c.1.as_str())
        .to_string();
    let items = choices
        .iter()
        .map(|c| DropdownItem::new(c.1.as_str(), c.0 == now))
        .collect();
    dropdown(&key, s, theme, &shown, Some(w), ROW_H, items, move |s, i| {
        commit_cells(s);

        if let Some(c) = choices.get(i) {
            pick(s, &c.0);
        }
    })
    .help(help)
}

/// A number as its field shows it: short, but not rounded away.
fn number(v: f64) -> String {
    format!("{}", (v * 1e4).round() / 1e4)
}

pub(super) fn param_row(s: &AppState, theme: &Theme, i: usize, p: &CompositeExposedParam) -> El {
    let count = s.composite_editor.params.len();
    let text_cell = |part: &str,
                     help: &'static str,
                     placeholder: &'static str,
                     now: &str,
                     w: f32,
                     set: fn(&mut CompositeExposedParam, String)| {
        cell(
            s,
            theme,
            format!("ce/ep/{i}/{part}"),
            (tr(help), tr(placeholder)),
            now,
            w,
            move |s, typed| {
                if let Some(p) = s.composite_editor.params.get_mut(i) {
                    set(p, typed.trim().to_string());
                }
            },
        )
    };
    let number_cell =
        |part: &str, words: &'static str, now: f64, plain: f64, set: fn(&mut CompositeExposedParam, f64)| {
            cell(
                s,
                theme,
                format!("ce/ep/{i}/{part}"),
                (tr(words), tr(words)),
                &number(now),
                62.0,
                move |s, typed| {
                    if let Some(p) = s.composite_editor.params.get_mut(i) {
                        set(p, parse_typed_number(typed.trim()).unwrap_or(plain));
                    }
                },
            )
        };
    let nodes: Vec<(String, String)> = effect_nodes(s)
        .into_iter()
        .map(|n| (n.id.clone(), node_words(s, n)))
        .collect();
    let gone = !p.node_id.is_empty() && !nodes.iter().any(|n| n.0 == p.node_id);
    let keys: Vec<(String, String)> = node_params(s, &p.node_id)
        .iter()
        .map(|k| (k.key.clone(), format!("{} ({})", k.name, k.key)))
        .collect();
    let node_id = p.node_id.clone();
    let curve = if p.curve.is_empty() { "linear" } else { p.curve.as_str() };
    let fields = row()
        .grow(1.0)
        .w(0.0)
        .min_w(0.0)
        .gap(5.0)
        .flex_wrap()
        .child(text_cell(
            "id",
            "common.parameterId",
            "composites.paramId",
            &p.param_id,
            100.0,
            |p, v| p.param_id = v,
        ))
        .child(text_cell(
            "name",
            "composites.displayName",
            "common.displayName",
            &p.display_name,
            98.0,
            |p, v| p.display_name = v,
        ))
        .child(select(
            s,
            theme,
            format!("ce/ep/{i}/node"),
            tr("composites.targetNode"),
            140.0,
            nodes,
            &p.node_id,
            move |s, id| retarget(s, i, id, None),
        ))
        .child(select(
            s,
            theme,
            format!("ce/ep/{i}/param"),
            tr("composites.nodeParameter"),
            140.0,
            keys,
            &p.node_param_key,
            move |s, key| retarget(s, i, &node_id, Some(key)),
        ))
        .child(number_cell(
            "min",
            "common.min",
            p.min_value.unwrap_or(0.0),
            0.0,
            |p, v| p.min_value = Some(v),
        ))
        .child(number_cell(
            "max",
            "common.max",
            p.max_value.unwrap_or(1.0),
            1.0,
            |p, v| p.max_value = Some(v),
        ))
        .child(number_cell(
            "default",
            "common.default",
            p.default_value.unwrap_or(0.0),
            0.0,
            |p, v| p.default_value = Some(v),
        ))
        .child(text_cell(
            "unit",
            "composites.unit",
            "composites.unit",
            &p.unit,
            52.0,
            |p, v| p.unit = v,
        ))
        .child(select(
            s,
            theme,
            format!("ce/ep/{i}/curve"),
            tr("composites.taperCurve"),
            78.0,
            CURVES.iter().map(|c| (c.0.to_string(), tr(c.1).to_string())).collect(),
            curve,
            move |s, curve| {
                if let Some(p) = s.composite_editor.params.get_mut(i) {
                    p.curve = curve.to_string();
                }
            },
        ));
    let swap = |to: usize| {
        move |s: &mut AppState| {
            commit_cells(s);
            let list = &mut s.composite_editor.params;

            if i < list.len() && to < list.len() {
                list.swap(i, to);
            }
        }
    };
    frame(theme, format!("ce/ep/{i}"))
        .child(fields)
        .children(gone.then(|| missing_node(theme)))
        .child(small_button(
            s,
            theme,
            format!("ce/ep-up/{i}"),
            (None, Some("↑")),
            tr("common.moveUp"),
            i == 0,
            swap(i.wrapping_sub(1)),
        ))
        .child(small_button(
            s,
            theme,
            format!("ce/ep-dn/{i}"),
            (None, Some("↓")),
            tr("common.moveDown"),
            i + 1 >= count,
            swap(i + 1),
        ))
        .child(small_button(
            s,
            theme,
            format!("ce/ep-rm/{i}"),
            (Some("ui-close"), None),
            tr("common.remove"),
            false,
            move |s| {
                commit_cells(s);

                if i < s.composite_editor.params.len() {
                    s.composite_editor.params.remove(i);
                }
            },
        ))
}

pub(super) fn resource_row(s: &AppState, theme: &Theme, i: usize, r: &CompositeExposedResource) -> El {
    let text_cell = |part: &str,
                     help: &'static str,
                     placeholder: &'static str,
                     now: &str,
                     w: f32,
                     set: fn(&mut CompositeExposedResource, &str)| {
        cell(
            s,
            theme,
            format!("ce/er/{i}/{part}"),
            (tr(help), tr(placeholder)),
            now,
            w,
            move |s, typed| {
                if let Some(r) = s.composite_editor.resources.get_mut(i) {
                    set(r, typed.trim());
                }
            },
        )
    };
    let nodes: Vec<(String, String)> = effect_nodes(s)
        .into_iter()
        .filter(|n| !node_resource_type(s, n).is_empty())
        .map(|n| (n.id.clone(), node_words(s, n)))
        .collect();
    let gone = !r.node_id.is_empty() && !effect_nodes(s).iter().any(|n| n.id == r.node_id);
    let browse = r.allow_browse_file;
    let fields = row()
        .grow(1.0)
        .w(0.0)
        .min_w(0.0)
        .gap(5.0)
        .center_y()
        .flex_wrap()
        .child(text_cell(
            "id",
            "common.resourceId",
            "common.resourceId",
            &r.resource_id,
            110.0,
            |r, v| r.resource_id = v.to_string(),
        ))
        .child(text_cell(
            "name",
            "composites.displayName",
            "common.displayName",
            &r.display_name,
            130.0,
            |r, v| r.display_name = v.to_string(),
        ))
        .child(select(
            s,
            theme,
            format!("ce/er/{i}/node"),
            tr("composites.targetNode"),
            190.0,
            nodes,
            &r.node_id,
            move |s, id| {
                let kind = effect_nodes(s)
                    .into_iter()
                    .find(|n| n.id == id)
                    .map(|n| node_resource_type(s, n))
                    .unwrap_or_default();

                if let Some(r) = s.composite_editor.resources.get_mut(i) {
                    r.node_id = id.to_string();

                    if !kind.is_empty() {
                        r.resource_type = kind;
                    }
                }
            },
        ))
        .child(text_cell(
            "type",
            "composites.resourceType",
            "composites.typeNamIr",
            &r.resource_type,
            90.0,
            |r, v| r.resource_type = v.to_string(),
        ))
        .child(text_cell(
            "slot",
            "composites.innerSlotIndex",
            "composites.innerSlotIndex",
            &r.resource_index.to_string(),
            52.0,
            |r, v| r.resource_index = parse_typed_number(v).map_or(0, |v| v.clamp(0.0, 64.0) as i32),
        ))
        .child(
            row()
                .h(ROW_H)
                .gap(5.0)
                .center_y()
                .help(tr("composites.allowBrowsingLocalFiles"))
                .child(
                    toggle_switch(
                        &format!("ce/er-br/{i}"),
                        theme,
                        browse,
                        false,
                        move |s: &mut AppState| {
                            if let Some(r) = s.composite_editor.resources.get_mut(i) {
                                r.allow_browse_file = !browse;
                            }
                        },
                    )
                    .label(tr("composites.allowBrowsingLocalFiles")),
                )
                .child(
                    text(tr("common.browse"))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.modal_text_secondary()),
                ),
        );
    frame(theme, format!("ce/er/{i}"))
        .child(fields)
        .children(gone.then(|| missing_node(theme)))
        .child(small_button(
            s,
            theme,
            format!("ce/er-rm/{i}"),
            (Some("ui-close"), None),
            tr("common.remove"),
            false,
            move |s| {
                commit_cells(s);

                if i < s.composite_editor.resources.len() {
                    s.composite_editor.resources.remove(i);
                }
            },
        ))
}

// ── Everything that can be exposed ──────────────────────────────────────────────

/// Each parameter and resource slot of the chain, with a button that exposes it or takes it back.
pub(super) fn quick_list(s: &AppState, theme: &Theme) -> El {
    let ce = &*s.composite_editor;
    let mut list = col()
        .w_full()
        .gap(4.0)
        .child(row().w_full().child(spacer()).child(skinned_button(
            "ce/adv-tog",
            theme,
            &s.assets,
            if ce.show_advanced {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            None,
            Some(tr("app.showAdvancedParams")),
            None,
            22.0,
            9.5,
            false,
            |s| s.composite_editor.show_advanced = !s.composite_editor.show_advanced,
        )));

    for node in effect_nodes(s) {
        let name = s.client.node_display_name(node);

        for p in node_params(s, &node.id) {
            if p.advanced && !ce.show_advanced {
                continue;
            }

            let exposed = ce
                .params
                .iter()
                .any(|e| e.node_id == node.id && e.node_param_key == p.key);
            let label = format!("{name}: {}", p.name);
            let words = if p.advanced {
                tr_args("app.adv", &[("label", &label)])
            } else {
                label.clone()
            };
            let (id, info) = (node.id.clone(), p.clone());
            list = list.child(quick_line(
                s,
                theme,
                format!("ce/ptog/{}/{}", node.id, p.key),
                &words,
                exposed,
                move |s| toggle_param(s, &id, &info, &label),
            ));
        }

        let kind = node_resource_type(s, node);

        if kind.is_empty() {
            continue;
        }

        let slots = if node.node_type.eq_ignore_ascii_case(crate::model::GUID_IR_CAB) {
            2
        } else {
            1
        };

        for slot in 0..slots {
            let exposed = ce
                .resources
                .iter()
                .any(|r| r.node_id == node.id && r.resource_index == slot);
            let words = if slots > 1 {
                tr_args(
                    "app.slot",
                    &[
                        ("dname", &name),
                        ("rtype", &kind.to_uppercase()),
                        ("slot", &(if slot == 0 { "A" } else { "B" })),
                    ],
                )
            } else {
                format!("{name} ({})", kind.to_uppercase())
            };
            let (id, kind, label) = (node.id.clone(), kind.clone(), words.clone());
            list = list.child(quick_line(
                s,
                theme,
                format!("ce/rtog/{}/{slot}", node.id),
                &words,
                exposed,
                move |s| toggle_resource(s, &id, &kind, slot, &label),
            ));
        }
    }

    list
}

fn quick_line(
    s: &AppState,
    theme: &Theme,
    key: String,
    words: &str,
    exposed: bool,
    press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .w_full()
        .px(8.0)
        .py(4.0)
        .gap(8.0)
        .center_y()
        .radius(5.0)
        .fill(if exposed { theme.accent_tint() } else { theme.input() })
        .child(
            text(words)
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.modal_text())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(skinned_button(
            &key,
            theme,
            &s.assets,
            if exposed { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(if exposed { tr("app.exposed") } else { tr("app.expose") }),
            None,
            22.0,
            9.5,
            false,
            press,
        ))
}

fn toggle_param(s: &mut AppState, node_id: &str, info: &EffectParamInfo, label: &str) {
    commit_cells(s);
    let list = &mut s.composite_editor.params;
    let before = list.len();
    list.retain(|p| p.node_id != node_id || p.node_param_key != info.key);

    if list.len() == before {
        list.push(CompositeExposedParam {
            param_id: format!("{node_id}_{}", info.key),
            display_name: label.to_string(),
            node_id: node_id.to_string(),
            node_param_key: info.key.clone(),
            min_value: Some(info.min_value),
            max_value: Some(info.max_value),
            default_value: Some(info.default_value),
            unit: info.unit.clone(),
            curve: if info.log_taper { "log" } else { "linear" }.to_string(),
        });
    }
}

fn toggle_resource(s: &mut AppState, node_id: &str, kind: &str, slot: i32, label: &str) {
    commit_cells(s);
    let list = &mut s.composite_editor.resources;
    let before = list.len();
    list.retain(|r| r.node_id != node_id || r.resource_index != slot);

    if list.len() == before {
        list.push(CompositeExposedResource {
            resource_id: if slot == 0 {
                format!("res_{node_id}")
            } else {
                format!("res_{node_id}_b")
            },
            display_name: label.to_string(),
            node_id: node_id.to_string(),
            resource_type: kind.to_string(),
            resource_index: slot,
            allow_browse_file: true,
            ..Default::default()
        });
    }
}
