//! The flyout for a parameter with too many choices for a knob (`paramsPanel/enumPicker.ts`): the
//! groups as tiles with their pictures, a search box, and the choices under subgroup headings.

use crate::app_state::AppState;
use crate::i18n::{tr, tr_args};
use crate::model::*;
use crate::text_field::TextEdit;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::widgets::{icon_el, icon_rect_el};
use rune::{Color, Cursor, El, GridTrack, Key, Tx, col, el, row, text, text_input};

const FLYOUT_WIDTH: f32 = 420.0;
/// With less room than this under the trigger, the flyout opens over it when there is more there.
const PREFERRED_HEIGHT: f32 = 480.0;
const SCROLL_KEY: &str = "enum/scroll";
const SEARCH_KEY: &str = "enum/search";

/// The picture an effect names for a choice, or a plain outline.
pub fn picker_icon(name: &str) -> &'static str {
    match name {
        "pickup-single" => "ui-pickup-single",
        "pickup-p90" => "ui-pickup-p90",
        "pickup-humbucker" => "ui-pickup-humbucker",
        "pickup-active" => "ui-pickup-active",
        "pickup-custom" => "ui-pickup-custom",
        "eq-bell" => "ui-eq-bell",
        "eq-low-shelf" => "ui-eq-low-shelf",
        "eq-high-shelf" => "ui-eq-high-shelf",
        "eq-low-cut" => "ui-eq-low-cut",
        "eq-high-cut" => "ui-eq-high-cut",
        "eq-notch" => "ui-eq-notch",
        _ => "ui-pickup-other",
    }
}

fn choice_info(p: &EffectParamInfo, idx: usize) -> ParamLabelInfo {
    p.label_info.get(idx).cloned().unwrap_or_default()
}

fn step_of(p: &EffectParamInfo) -> f64 {
    if p.step > 0.0 { p.step } else { 1.0 }
}

/// The choice a value lands on.
fn choice_index(p: &EffectParamInfo, value: f64) -> usize {
    let idx = ((value - p.min_value) / step_of(p)).round().max(0.0) as usize;
    idx.min(p.labels.len().saturating_sub(1))
}

/// The groups in the order they first come, each with its picture.
fn choice_groups(p: &EffectParamInfo) -> Vec<(String, String)> {
    let mut groups: Vec<(String, String)> = Vec::new();

    for li in &p.label_info {
        if !li.group.is_empty() && !groups.iter().any(|(g, _)| g == &li.group) {
            groups.push((li.group.clone(), li.icon.clone()));
        }
    }

    groups
}

/// The choices in `group` (every one, when it is empty) whose text has every word of `query`.
fn filter_choices(p: &EffectParamInfo, group: &str, query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    (0..p.labels.len())
        .filter(|&i| {
            let li = choice_info(p, i);

            if !group.is_empty() && li.group != group {
                return false;
            }

            let hay = format!("{} {} {}", p.labels[i], li.subgroup, li.group).to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .collect()
}

/// Opens the flyout under its trigger, on the current choice's group.
pub fn open_enum_picker(s: &mut AppState, node_id: &str, p: &EffectParamInfo, value: f64) {
    let same = s
        .enum_menu
        .as_ref()
        .is_some_and(|m| m.node_id == node_id && m.param_key == p.key);

    // The trigger that opened it closes it.
    if same {
        s.enum_menu = None;
        return;
    }

    s.enum_picker_search = TextEdit::new("");
    s.enum_picker_group = choice_info(p, choice_index(p, value)).group;
    s.enum_picker_scroll_due = true;
    s.pending_focus_key = Some(SEARCH_KEY.to_string());
    s.enum_menu = Some(EnumMenuState {
        node_id: node_id.to_string(),
        param_key: p.key.clone(),
    });
}

/// The picker's button: the current choice's picture, name and kind.
pub fn enum_picker_trigger(s: &AppState, node: &GraphNode, p: &EffectParamInfo, theme: &Theme) -> El {
    let value = node.param(&p.key, p.default_value);
    let idx = choice_index(p, value);
    let label = p.labels.get(idx).cloned().unwrap_or_default();
    let info = choice_info(p, idx);
    let sub = if !info.subgroup.is_empty() && info.subgroup != label {
        info.subgroup.as_str()
    } else {
        info.group.as_str()
    };
    let open = s
        .enum_menu
        .as_ref()
        .is_some_and(|m| m.node_id == node.id && m.param_key == p.key);
    let anchor = trigger_anchor(&node.id, &p.key);
    let (nid, param) = (node.id.clone(), p.clone());
    let mut names = col().grow(1.0).min_w(0.0).child(
        text(label.as_str())
            .font(theme.ui_font(12.0, 600.0))
            .color(theme.text())
            .truncate(),
    );

    if !sub.is_empty() {
        names = names.child(
            text(sub)
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.text_secondary())
                .truncate(),
        );
    }

    row()
        .key(anchor.clone())
        .role("button")
        .label(format!("{}: {label}", p.name))
        .help(if info.detail.is_empty() {
            label.clone()
        } else {
            info.detail.clone()
        })
        .w_full()
        .min_w(180.0)
        .max_w(280.0)
        .pl(8.0)
        .pr(10.0)
        .py(6.0)
        .gap(8.0)
        .center_y()
        .radius(theme.corner(8.0))
        .fill(theme.input())
        .border(1.0, if open { theme.accent() } else { theme.border() })
        .hover_border(theme.accent())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .child(icon_rect_el(
            &s.assets,
            picker_icon(&info.icon),
            40.0,
            25.0,
            theme.accent(),
        ))
        .child(names)
        .child(icon_el(&s.assets, "ui-chevron-down", 12.0, theme.text_secondary()))
        .on_press(move |s: &mut AppState| open_enum_picker(s, &nid, &param, value))
        .on_drawn_layout_tx(move |s: &mut AppState, r, tx: &mut Tx| {
            s.anchor_rects.insert(anchor.clone(), r);
            tx.live_only();
        })
}

fn trigger_anchor(node_id: &str, key: &str) -> String {
    format!("enum-trigger/{node_id}/{key}")
}

fn option_key(idx: usize) -> String {
    format!("enum/{idx}")
}

fn choose(s: &mut AppState, node_id: &str, key: &str, value: f64) {
    s.enum_menu = None;
    s.proto.set_node_param(&mut s.client, node_id, key, value);
    s.request_response_if_needed();
}

fn group_tile(s: &AppState, name: &str, label: &str, icon: El, count: usize, theme: &Theme) -> El {
    let on = s.enum_picker_group == name;
    let target = name.to_string();
    col()
        .key(format!("enum/g/{name}"))
        .role("radio")
        .label(format!("{label} {count}"))
        .items_center()
        .gap(3.0)
        .px(4.0)
        .pt(7.0)
        .pb(5.0)
        .radius(theme.corner(8.0))
        .fill(if on {
            set_alpha(theme.accent(), 0.14)
        } else {
            set_alpha(theme.modal_text(), 0.05)
        })
        .border(1.0, if on { theme.accent() } else { theme.modal_border() })
        .hover_border(theme.accent())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| s.enum_picker_group = target.clone())
        .child(el().size(36.0, 22.0).center().child(icon))
        .child(
            text(label)
                .font(theme.ui_font(10.0, 600.0))
                .color(theme.modal_text())
                .truncate(),
        )
        .child(
            text(count.to_string())
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_secondary()),
        )
}

struct Row<'a> {
    param: &'a EffectParamInfo,
    node_id: &'a str,
    idx: usize,
    selected: bool,
    /// The choices the arrows go to, in the order shown.
    order: std::rc::Rc<Vec<usize>>,
    at: usize,
}

fn option_row(s: &AppState, r: Row, theme: &Theme) -> El {
    let info = choice_info(r.param, r.idx);
    let label = r.param.labels[r.idx].as_str();
    let value = r.param.min_value + r.idx as f64 * step_of(r.param);
    let (nid, key) = (r.node_id.to_string(), r.param.key.clone());
    let (order, at) = (r.order, r.at);
    let mut names = col().grow(1.0).min_w(0.0).child(
        text(label)
            .font(theme.ui_font(12.0, 600.0))
            .color(theme.modal_text())
            .truncate(),
    );

    if !info.detail.is_empty() {
        names = names.child(
            text(info.detail.as_str())
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.modal_text_secondary())
                .truncate(),
        );
    }

    row()
        .key(option_key(r.idx))
        .role("option")
        .label(label)
        .w_full()
        .pl(5.0)
        .pr(8.0)
        .py(4.0)
        .gap(9.0)
        .center_y()
        .radius(theme.corner(8.0))
        .fill(if r.selected {
            set_alpha(theme.accent(), 0.12)
        } else {
            Color::TRANSPARENT
        })
        .border(
            1.0,
            if r.selected {
                set_alpha(theme.accent(), 0.55)
            } else {
                Color::TRANSPARENT
            },
        )
        .hover_fill(set_alpha(theme.modal_text(), 0.08))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| choose(s, &nid, &key, value))
        .on_key(move |_s: &mut AppState, ev, tx| {
            let last = order.len().saturating_sub(1);

            let to = match &ev.key {
                Key::Down => (at + 1).min(last),
                // Up from the first goes back to the search box.
                Key::Up if at == 0 => {
                    tx.focus(SEARCH_KEY, true);
                    return true;
                }
                Key::Up => at - 1,
                Key::Home => 0,
                Key::End => last,
                _ => return false,
            };

            tx.focus(option_key(order[to]), true);
            true
        })
        .child(icon_rect_el(
            &s.assets,
            picker_icon(&info.icon),
            34.0,
            21.0,
            theme.accent(),
        ))
        .child(names)
        .child(if r.selected {
            icon_el(&s.assets, "ui-check", 14.0, theme.accent())
        } else {
            el().size(14.0, 14.0)
        })
}

pub fn build_enum_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(em) = &s.enum_menu else {
        return el();
    };
    let preset = s.client.active_preset.as_ref();
    let Some(node) = preset.and_then(|p| p.graph.find_node(&em.node_id)) else {
        return el();
    };
    let info = s.client.node_effect_info(node);
    let Some(param) = info.as_ref().and_then(|e| e.find_param(&em.param_key)) else {
        return el();
    };
    let current = choice_index(param, node.param(&param.key, param.default_value));
    let query = s.enum_picker_search.text.trim();
    let visible = std::rc::Rc::new(filter_choices(param, &s.enum_picker_group, query));

    let mut list = col().w_full().gap(1.0);
    let mut last_subgroup = String::new();

    if visible.is_empty() {
        list = list.child(
            el().w_full().py(18.0).center().child(
                text(tr("common.nothingMatches"))
                    .font(theme.ui_font(12.0, 400.0))
                    .color(theme.modal_text_secondary()),
            ),
        );
    }

    for (at, &idx) in visible.iter().enumerate() {
        let sub = choice_info(param, idx).subgroup;

        if sub != last_subgroup && !sub.is_empty() {
            list = list.child(
                el().w_full().px(6.0).pt(6.0).pb(3.0).child(
                    text(sub.to_uppercase())
                        .font(theme.ui_font(10.0, 700.0).tracking(0.8))
                        .color(theme.modal_text_secondary()),
                ),
            );
        }

        last_subgroup = sub;
        let shown = Row {
            param,
            node_id: &node.id,
            idx,
            selected: idx == current,
            order: visible.clone(),
            at,
        };
        let mut option = option_row(s, shown, theme);

        // Opens with the current choice in view.
        if idx == current && s.enum_picker_scroll_due {
            option = option.on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
                if s.enum_picker_scroll_due
                    && let Some(&[_, top, _, h]) = s.anchor_rects.get(SCROLL_KEY)
                {
                    s.enum_picker_scroll_due = false;
                    tx.scroll_to(SCROLL_KEY, 0.0, (r[1] - top - h * 0.5).max(0.0));
                }
            });
        }

        list = list.child(option);
    }

    let first = visible.first().copied();
    let (nid, key) = (node.id.clone(), param.key.clone());
    let first_value = first.map(|i| param.min_value + i as f64 * step_of(param));
    let header = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            text(param.name.to_uppercase())
                .font(theme.ui_font(11.0, 700.0).tracking(0.88))
                .color(theme.modal_text_secondary()),
        )
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .h(28.0)
                .px(9.0)
                .center_y()
                .radius(theme.corner(6.0))
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.enum_picker_search, theme.ui_font(12.0, 400.0))
                        .key(SEARCH_KEY)
                        .single_line()
                        .label(tr_args("effects.search", &[("name", &param.name)]))
                        .help(tr_args("effects.search", &[("name", &param.name)]))
                        .placeholder(
                            tr_args("effects.searchChoices", &[("count", &param.labels.len())]),
                            theme.modal_text_muted(),
                        )
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .autofocus()
                        .on_edit(|s: &mut AppState| &mut s.enum_picker_search)
                        .on_submit(move |s: &mut AppState, _tx| {
                            if let Some(v) = first_value {
                                choose(s, &nid, &key, v);
                            }
                        })
                        .on_input_key(move |_s: &mut AppState, ev, tx| match (&ev.key, first) {
                            (Key::Down, Some(idx)) => {
                                tx.focus(option_key(idx), true);
                                true
                            }
                            _ => false,
                        }),
                ),
        );

    let groups = choice_groups(param);
    let tiles = (groups.len() > 1).then(|| {
        let found = filter_choices(param, "", query);
        let count = |g: &str| found.iter().filter(|&&i| choice_info(param, i).group == g).count();
        let all = icon_el(&s.assets, "sliders", 22.0, theme.accent());
        let columns = vec![GridTrack::fr(1.0); groups.len() + 1];
        el().w_full()
            .grid_columns(&columns)
            .gap(6.0)
            .label(tr("common.kind"))
            .child(group_tile(s, "", tr("common.all"), all, found.len(), theme))
            .children(groups.iter().map(|(name, icon)| {
                let picture = icon_rect_el(&s.assets, picker_icon(icon), 36.0, 22.0, theme.accent());
                group_tile(s, name, name, picture, count(name), theme)
            }))
    });

    // Under the trigger, or over it when there is more room there.
    let [ax, ay, _, ah] = s
        .anchor_rects
        .get(&trigger_anchor(&node.id, &param.key))
        .copied()
        .unwrap_or([s.viewport[0] * 0.5 - 200.0, 60.0, 0.0, 0.0]);
    let below = s.viewport[1] - (ay + ah) - 14.0;
    let above = ay - 14.0;
    let opens_above = below < PREFERRED_HEIGHT && above > below;
    let max_h = if opens_above { above } else { below }.max(160.0);
    let width = s.fit_w(FLYOUT_WIDTH);
    let x = ax.clamp(8.0, (s.viewport[0] - width - 8.0).max(8.0));
    let card = col()
        .key("enum-menu/card")
        .w(width)
        .max_h(max_h)
        .padding(10.0)
        .gap(8.0)
        .radius(theme.corner(12.0))
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .label(param.name.as_str())
        .on_press(|_: &mut AppState| {})
        .child(header)
        .children(tiles)
        .child(
            col()
                .key(SCROLL_KEY)
                .role("listbox")
                .label(param.name.as_str())
                .w_full()
                // Not grown: the card is as tall as its content, which would leave this no height.
                .shrink()
                .min_h(0.0)
                .pr(SCROLL_BAR_W)
                .scroll_with_bar(theme)
                .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
                    s.anchor_rects.insert(SCROLL_KEY.to_string(), r);
                    tx.live_only();
                })
                .child(list),
        );

    // Over the trigger the card hangs from its bottom edge, whatever its height.
    let placed = if opens_above {
        col().absolute(x, 8.0).w(width).h(max_h).justify_end().child(card)
    } else {
        card.absolute(x, (ay + ah + 6.0).min((s.viewport[1] - max_h - 8.0).max(8.0)))
    };
    el().key("enum-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.enum_menu = None)
        .child(placed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picker() -> EffectParamInfo {
        let info = |group: &str, subgroup: &str, icon: &str| ParamLabelInfo {
            group: group.to_string(),
            subgroup: subgroup.to_string(),
            icon: icon.to_string(),
            detail: "wound by hand".to_string(),
        };
        EffectParamInfo {
            key: "pickup".to_string(),
            labels: ["Bright", "Warm", "Hot"].map(String::from).to_vec(),
            label_info: vec![
                info("Single coil", "Vintage", "pickup-single"),
                info("Humbucker", "Vintage", "pickup-humbucker"),
                info("Humbucker", "Modern", "pickup-humbucker"),
            ],
            min_value: 0.0,
            step: 1.0,
            ..Default::default()
        }
    }

    #[test]
    fn search_looks_in_the_name_and_its_kinds_but_not_the_detail() {
        let p = picker();
        assert_eq!(filter_choices(&p, "", ""), [0, 1, 2]);
        assert_eq!(filter_choices(&p, "Humbucker", ""), [1, 2]);
        assert_eq!(filter_choices(&p, "", "vintage hum"), [1]);
        assert!(filter_choices(&p, "", "wound").is_empty());
    }

    #[test]
    fn each_eq_band_type_has_its_own_curve() {
        for curve in ["bell", "low-shelf", "high-shelf", "low-cut", "high-cut", "notch"] {
            assert_eq!(picker_icon(&format!("eq-{curve}")), format!("ui-eq-{curve}"));
        }
    }

    #[test]
    fn groups_keep_their_order_and_first_picture() {
        let groups = choice_groups(&picker());
        let names: Vec<_> = groups.iter().map(|(g, i)| (g.as_str(), i.as_str())).collect();
        assert_eq!(
            names,
            [("Single coil", "pickup-single"), ("Humbucker", "pickup-humbucker")]
        );
    }

    #[test]
    fn a_value_past_the_ends_is_the_last_choice() {
        assert_eq!(choice_index(&picker(), 9.0), 2);
        assert_eq!(choice_index(&picker(), -3.0), 0);
    }
}
