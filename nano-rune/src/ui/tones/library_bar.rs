use super::*;
use crate::ui::library::listing::Listing;
use crate::ui::library::row::LibRow;
use crate::ui::library::{self, Surface};

/// The node a row loads on. A node whose slot category fits the file comes first (a pedal model
/// on the NAM pedal, a reverb IR on the convolution reverb), the selected one before the rest;
/// failing that, the selected node if it takes the type, else the first that does.
pub(crate) fn library_load_target(s: &AppState, resource_type: &str, category: &str) -> Option<String> {
    let p = s.client.active_preset.as_ref()?;
    let info = |n: &crate::model::GraphNode| s.client.find_effect_type(&n.node_type);
    let takes =
        |n: &crate::model::GraphNode| info(n).is_some_and(|e| e.resource_type.eq_ignore_ascii_case(resource_type));
    let fits = |n: &crate::model::GraphNode| {
        takes(n)
            && !category.is_empty()
            && crate::model_ext::resource_slot_category_hint(
                &p.graph,
                n,
                info(n).map(|e| e.category.as_str()).unwrap_or(""),
                resource_type,
            )
            .is_some_and(|h| crate::model_ext::category_matches_hint(category, h))
    };
    let selected = p.graph.find_node(&s.selected_node_id);
    selected
        .filter(|n| fits(n))
        .or_else(|| p.graph.nodes.iter().find(|n| fits(n)))
        .or_else(|| selected.filter(|n| takes(n)))
        .or_else(|| p.graph.nodes.iter().find(|n| takes(n)))
        .map(|n| n.id.clone())
}

/// The floating chain strip shown while a Models & IRs row is dragged: every node that takes the
/// file is a drop target, the one ▶ and Load on Node would use marked first (as Nano Q's strip).
pub fn build_library_drop_strip(s: &AppState, theme: &Theme) -> El {
    let Some(d) = s.dragging_library.as_ref() else {
        return el();
    };
    let Some(p) = s.client.active_preset.as_ref() else {
        return el();
    };
    let best = library_load_target(s, &d.resource_type, &d.category);
    let mut chips = row().gap(8.0).center_y().flex_wrap();
    let mut any = false;

    for n in &p.graph.nodes {
        let Some(info) = s.client.find_effect_type(&n.node_type) else {
            continue;
        };

        if !info.resource_type.eq_ignore_ascii_case(&d.resource_type) {
            continue;
        }

        any = true;
        let label = if n.title.is_empty() {
            info.name.clone()
        } else {
            n.title.clone()
        };
        let current = n
            .resource_at(0)
            .and_then(|r| {
                s.client
                    .find_library_resource(&r.resource_type, &r.resource_id)
                    .map(|l| l.name.clone())
            })
            .unwrap_or_default();
        let hover = s.library_drop_hover.as_deref() == Some(n.id.as_str());
        let is_best = best.as_deref() == Some(n.id.as_str());
        let (nid_h, nid_drop, rtype) = (n.id.clone(), n.id.clone(), d.resource_type.clone());
        chips = chips.child(
            col()
                .key(format!("tlib/drop/{}", n.id))
                .min_w(150.0)
                .px(12.0)
                .py(8.0)
                .gap(2.0)
                .radius(8.0)
                .fill(if hover { theme.accent() } else { theme.card() })
                .border(
                    if is_best || hover { 2.0 } else { 1.0 },
                    if is_best || hover {
                        theme.accent()
                    } else {
                        theme.border()
                    },
                )
                .accepts_payload(move |_s: &AppState, payload| {
                    payload
                        .downcast_ref::<crate::app_state::LibraryResourceDrag>()
                        .is_some_and(|x| x.resource_type.eq_ignore_ascii_case(&rtype))
                })
                .on_payload_hover(move |s: &mut AppState, h, _tx| {
                    if h.left() {
                        if s.library_drop_hover.as_deref() == Some(nid_h.as_str()) {
                            s.library_drop_hover = None;
                        }
                    } else {
                        s.library_drop_hover = Some(nid_h.clone());
                    }
                })
                .on_payload_drop_as::<AppState, crate::app_state::LibraryResourceDrag>(move |s, x, _pt, _tx| {
                    s.dragging_library = None;
                    s.library_drop_hover = None;

                    library::drop::drop_on_node(s, &nid_drop, &x);
                })
                .child(
                    text(label)
                        .font(theme.ui_font(11.5, 700.0))
                        .color(if hover { theme.on_accent() } else { theme.text() })
                        .truncate(),
                )
                .child(
                    text(if current.is_empty() {
                        tr("common.empty").to_string()
                    } else {
                        current
                    })
                    .font(theme.ui_font(9.5, 500.0))
                    .color(if hover { theme.on_accent() } else { theme.text_muted() })
                    .truncate(),
                ),
        );
    }

    let body = if any {
        chips
    } else {
        row().child(
            text(tr("tones.noEffectInThisChain"))
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.text_muted()),
        )
    };
    el().absolute(0.0, 0.0).w_full().h_full().child(
        col()
            .key("tlib/drop-strip")
            .absolute(16.0, (s.viewport[1] - 150.0).max(80.0))
            .w((s.viewport[0] - 32.0).max(200.0))
            .padding(12.0)
            .gap(8.0)
            .radius(12.0)
            .fill(theme.modal_bg())
            .border(1.0, theme.accent())
            .shadow(12.0, 28.0, crate::theme::argb(0x99000000))
            .child(
                text(tr_args("tones.dropOnAnEffect", &[("name", &d.name)]))
                    .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                    .color(theme.text_muted())
                    .truncate(),
            )
            .child(body),
    )
}

/// Loads a row for a listen, remembering what its node held the first time.
pub(crate) fn audition_row(s: &mut AppState, row: &LibRow) {
    let Some(nid) = library_load_target(s, &row.resource_type, &row.category) else {
        s.client.set_toast(tr("tones.noEffectInTheChain"));
        return;
    };
    let same_session = s
        .audition
        .as_ref()
        .is_some_and(|a| a.node_id == nid && a.preset_id == s.client.active_preset_id);

    if !same_session {
        let (orig_id, orig_path, label) = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(&nid))
            .map(|n| {
                let r = n.resource_at(0);
                (
                    r.map(|r| r.resource_id.clone()).unwrap_or_default(),
                    r.map(|r| r.file_path.clone()).unwrap_or_default(),
                    if n.title.is_empty() {
                        s.client
                            .find_effect_type(&n.node_type)
                            .map(|e| e.name.clone())
                            .unwrap_or_default()
                    } else {
                        n.title.clone()
                    },
                )
            })
            .unwrap_or_default();
        s.audition = Some(crate::app_state::AuditionState {
            preset_id: s.client.active_preset_id.clone(),
            node_id: nid.clone(),
            node_label: label,
            resource_type: row.resource_type.clone(),
            original_id: orig_id,
            original_path: orig_path,
            current_key: String::new(),
            current_name: String::new(),
        });
    }

    if row.library_id.is_empty() || !row.origin_is_library {
        s.proto
            .set_node_resource_with_path(&mut s.client, &nid, &row.resource_type, "", &row.file_path, 0);
    } else {
        s.proto
            .set_node_resource(&mut s.client, &nid, &row.resource_type, &row.library_id, 0);
    }

    s.request_response_if_needed();

    if let Some(a) = s.audition.as_mut() {
        a.current_key = row.key.clone();
        a.current_name = row.name.clone();
    }
}

/// Hears a neighbour of the row playing, and shows where it is in the list.
fn audition_beside(s: &mut AppState, row: &LibRow) {
    let all = library::listing(s, Surface::Page);
    library::view::show_pack_of(s, Surface::Page, &all, row);
    library::view::reveal(s, Surface::Page, &row.key);
    audition_row(s, row);
}

/// The audition bar: what is playing on which node, its neighbours in the list, Keep and Put back.
pub(crate) fn build_audition_bar(s: &AppState, theme: &Theme, all: &Listing) -> Option<El> {
    let a = s.audition.as_ref()?;
    let node_alive = a.preset_id == s.client.active_preset_id
        && s.client
            .active_preset
            .as_ref()
            .is_some_and(|p| p.graph.find_node(&a.node_id).is_some());

    if !node_alive {
        return None;
    }

    let same_kind: Vec<&LibRow> = all
        .rows
        .iter()
        .filter(|r| r.is_available() && r.resource_type.eq_ignore_ascii_case(&a.resource_type))
        .collect();
    let pos = same_kind.iter().position(|r| r.key == a.current_key);
    let neighbour = |step: isize| -> Option<LibRow> {
        let n = same_kind.len() as isize;

        if n == 0 {
            return None;
        }

        let i = match pos {
            Some(p) => (p as isize + step).rem_euclid(n),
            None => 0,
        };

        same_kind.get(i as usize).map(|r| (*r).clone())
    };
    let (prev, next) = (neighbour(-1), neighbour(1));
    let has_steps = same_kind.len() > 1;
    Some(
        row()
            .key("tlib/audition")
            .w_full()
            .px(10.0)
            .py(6.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.accent_tint())
            .border(1.0, theme.accent())
            .child(icon_el(&s.assets, "ui-play", 11.0, theme.accent()))
            .child(
                text(tr_args(
                    "tones.listeningToOn",
                    &[("name", &a.current_name), ("nodeLabel", &a.node_label)],
                ))
                .font(theme.ui_font(11.0, 600.0))
                .color(theme.text())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
            )
            .child(skinned_button(
                "tlib/aud/prev",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-prev"),
                None,
                Some(24.0),
                24.0,
                11.0,
                !has_steps,
                move |s| {
                    if let Some(r) = &prev {
                        audition_beside(s, r);
                    }
                },
            ))
            .child(skinned_button(
                "tlib/aud/next",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-next"),
                None,
                Some(24.0),
                24.0,
                11.0,
                !has_steps,
                move |s| {
                    if let Some(r) = &next {
                        audition_beside(s, r);
                    }
                },
            ))
            .child(skinned_button(
                "tlib/aud/keep",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-check"),
                Some(tr("common.keep")),
                None,
                24.0,
                10.0,
                false,
                |s| {
                    s.audition = None;
                },
            ))
            .child(skinned_button(
                "tlib/aud/back",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-undo"),
                Some(tr("tones.putBack")),
                None,
                24.0,
                10.0,
                false,
                |s| {
                    if let Some(a) = s.audition.take() {
                        if !a.original_id.is_empty() || a.original_path.is_empty() {
                            s.proto
                                .set_node_resource(&mut s.client, &a.node_id, &a.resource_type, &a.original_id, 0);
                        } else {
                            s.proto.set_node_resource_with_path(
                                &mut s.client,
                                &a.node_id,
                                &a.resource_type,
                                "",
                                &a.original_path,
                                0,
                            );
                        }

                        s.request_response_if_needed();
                    }
                },
            )),
    )
}
