use super::*;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};

pub(super) fn build_mixer_inputs_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let incoming: Vec<(usize, String)> = s
        .client
        .active_preset
        .as_ref()
        .map(|p| {
            let mut list: Vec<(usize, String)> = p
                .graph
                .edges
                .iter()
                .filter(|e| e.to == node.id)
                .enumerate()
                .map(|(seq, e)| {
                    let port = if e.to_port >= 0 { e.to_port as usize } else { seq };
                    let name = p
                        .graph
                        .find_node(&e.from)
                        .map(|n| s.client.node_display_name(n))
                        .unwrap_or_else(|| tr_args("common.input3", &[("portIndex", &(port + 1))]));
                    (port, name)
                })
                .collect();
            list.sort_by_key(|(port, _)| *port);
            list.dedup_by_key(|(port, _)| *port);
            list
        })
        .unwrap_or_default();

    let mut card = col().w_full().padding(16.0).gap(12.0).child(
        col()
            .w_full()
            .gap(8.0)
            .child(
                text(tr_upper("common.inputChannels"))
                    .font(theme.ui_font(10.5, 600.0).tracking(0.5))
                    .color(theme.text_secondary()),
            )
            .child(el().w_full().h(1.0).fill(theme.border())),
    );

    if incoming.is_empty() {
        card = card.child(
            el().w_full().py(12.0).center().child(
                text(tr("common.noInputsConnectedConnectEffects"))
                    .font(theme.ui_font(11.0, 400.0))
                    .color(theme.text_muted()),
            ),
        );
        return apply_control_box(card, &theme.skin.group, None);
    }

    let mut strips = col().w_full().gap(10.0);

    for (port, src_name) in incoming {
        let lvl_key = format!("level_{port}");
        let pan_key = format!("pan_{port}");
        let dly_key = format!("delay_{port}");
        let mute_key = format!("mute_{port}");
        let lvl = node.param(&lvl_key, 0.0);
        let pan = node.param(&pan_key, 0.0);
        let dly = node.param(&dly_key, 0.0);
        let muted = node.param(&mute_key, 0.0) >= 0.5;
        let pan_txt = crate::model::format_pan(pan);
        let nid1 = node.id.clone();
        let nid1_t = node.id.clone();
        let nid2 = node.id.clone();
        let nid2_t = node.id.clone();
        let nid3 = node.id.clone();
        let nid4 = node.id.clone();
        let nid4_t = node.id.clone();
        let lk = lvl_key.clone();
        let lk_t = lvl_key.clone();
        let pk = pan_key.clone();
        let pk_t = pan_key.clone();
        let dk = dly_key.clone();
        let dk_t = dly_key.clone();
        let mk = mute_key.clone();

        let lvl_knob = with_midi_learn(
            rotary_knob_editable(
                s,
                &format!("mx/lvl/{}/{port}", node.id),
                theme,
                38.0,
                ((lvl + 60.0) / 72.0).clamp(0.0, 1.0) as f32,
                60.0 / 72.0,
                tr("common.level"),
                &format!("{lvl:.2}dB"),
                format!("{lvl:.2}"),
                None,
                move |s, norm| {
                    s.proto
                        .set_node_param(&mut s.client, &nid1, &lk, (norm as f64) * 72.0 - 60.0);
                },
                move |s, typed| {
                    s.proto
                        .set_node_param(&mut s.client, &nid1_t, &lk_t, typed.clamp(-60.0, 12.0));
                },
            ),
            crate::ui::widgets::node_param_midi_target(s, &node.id, &lvl_key),
            tr_args("customEffects.mixerInLevel", &[("port", &(port + 1))]),
        );
        let pan_knob = with_midi_learn(
            rotary_knob_editable(
                s,
                &format!("mx/pan/{}/{port}", node.id),
                theme,
                38.0,
                ((pan + 1.0) * 0.5).clamp(0.0, 1.0) as f32,
                0.5,
                tr("common.pan"),
                &pan_txt,
                pan_txt.clone(),
                None,
                move |s, norm| {
                    s.proto
                        .set_node_param(&mut s.client, &nid2, &pk, (norm as f64) * 2.0 - 1.0);
                },
                move |s, typed| {
                    let p = if typed.abs() > 1.0 {
                        (typed / 100.0).clamp(-1.0, 1.0)
                    } else {
                        typed.clamp(-1.0, 1.0)
                    };
                    s.proto.set_node_param(&mut s.client, &nid2_t, &pk_t, p);
                },
            ),
            crate::ui::widgets::node_param_midi_target(s, &node.id, &pan_key),
            tr_args("customEffects.mixerInPan", &[("port", &(port + 1))]),
        );
        let dly_knob = with_midi_learn(
            rotary_knob_editable(
                s,
                &format!("mx/dly/{}/{port}", node.id),
                theme,
                38.0,
                (dly / 60.0).clamp(0.0, 1.0) as f32,
                0.0,
                tr("common.delay"),
                &format!("{dly:.2}ms"),
                format!("{dly:.2}"),
                None,
                move |s, norm| {
                    s.proto.set_node_param(&mut s.client, &nid4, &dk, (norm as f64) * 60.0);
                },
                move |s, typed| {
                    s.proto
                        .set_node_param(&mut s.client, &nid4_t, &dk_t, typed.clamp(0.0, 60.0));
                },
            ),
            crate::ui::widgets::node_param_midi_target(s, &node.id, &dly_key),
            tr_args("customEffects.mixerInDelay", &[("port", &(port + 1))]),
        );

        let header = row()
            .w_full()
            .center_y()
            .gap(8.0)
            .pb(8.0)
            .child(
                text(src_name)
                    .font(theme.ui_font(11.0, 600.0))
                    .color(theme.text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(
                toggle_switch(&format!("mx/m/{}/{port}", node.id), theme, !muted, true, move |s| {
                    s.proto
                        .set_node_param(&mut s.client, &nid3, &mk, if muted { 0.0 } else { 1.0 });
                })
                .help(tr("common.mute")),
            )
            .child(
                el().w(44.0).child(
                    text(if muted { tr("common.muted") } else { tr("common.active") })
                        .font(theme.ui_font(9.5, 600.0))
                        .color(if muted { theme.error() } else { theme.success() }),
                ),
            );

        strips = strips.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(8.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(header)
                .child(el().w_full().h(1.0).fill(theme.border()))
                .child(
                    row()
                        .w_full()
                        .justify_around()
                        .gap(16.0)
                        .child(lvl_knob)
                        .child(pan_knob)
                        .child(dly_knob),
                ),
        );
    }

    card = card.child(strips);
    apply_control_box(card, &theme.skin.group, None)
}
// ── 9. Hosted VST3/AU Plugin (`pluginHostPanel.ts`) ────────────────────────────

pub(super) fn build_hosted_plugin_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let cur_ref = node.resource_at(0);
    let cur_id = cur_ref.map(|r| r.resource_id.clone()).unwrap_or_default();
    let cur_name = cur_ref
        .and_then(|r| {
            s.client
                .find_library_resource("plugin", &r.resource_id)
                .map(|lr| lr.name.clone())
                .or_else(|| {
                    if !r.resource_id.is_empty() {
                        Some(r.resource_id.clone())
                    } else {
                        None
                    }
                })
        })
        .unwrap_or_else(|| tr("effects.noPluginLoaded").to_string());

    let nid_open = node.id.clone();
    let nid_clr = node.id.clone();
    let nid_br = node.id.clone();
    let q = s.hosted_plugin_search.text.trim().to_lowercase();
    let favs_only = s.hosted_plugin_favs_only;
    let is_loading = s.client.ext.hosted_plugin_loading_node == node.id;
    let load_err = s.client.ext.hosted_plugin_errors.get(&node.id).cloned();
    let plugins: Vec<LibraryResource> = s
        .client
        .resources
        .get("plugin")
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| {
            let is_fav = p.favorite || s.client.ext.hosted_plugin_favorites.contains(&p.id);
            (!favs_only || is_fav)
                && (q.is_empty()
                    || p.name.to_lowercase().contains(&q)
                    || p.category.to_lowercase().contains(&q)
                    || p.creator.to_lowercase().contains(&q))
        })
        .collect();

    let mut list = col()
        .w_full()
        .max_h(220.0)
        .pr(SCROLL_BAR_W)
        .key(format!("plugins/list/{}", node.id))
        .scroll_with_bar(theme)
        .gap(3.0);

    if plugins.is_empty() {
        list = list.child(
            text(if favs_only {
                tr("customEffects.noFavouritePluginsYetStar")
            } else {
                tr("customEffects.noHostedVst3AuPlugins")
            })
            .font(theme.ui_font(11.0, 500.0))
            .color(theme.text_muted()),
        );
    } else {
        for p in plugins {
            let active = p.id == cur_id;
            let nid = node.id.clone();
            let pid = p.id.clone();
            let pid_fav = p.id.clone();
            let pid_del = p.id.clone();
            let pname_chk = p.name.clone();
            let is_fav = p.favorite || s.client.ext.hosted_plugin_favorites.contains(&p.id);
            let fmt_badge = {
                let lower = p.file_path.to_lowercase();

                if lower.ends_with(".vst3") || p.category.eq_ignore_ascii_case("vst3") {
                    "VST3"
                } else if lower.ends_with(".component") || p.category.eq_ignore_ascii_case("au") {
                    "AU"
                } else if lower.ends_with(".clap") || p.category.eq_ignore_ascii_case("clap") {
                    "CLAP"
                } else {
                    ""
                }
            };
            let meta = if !p.creator.is_empty() && !p.category.is_empty() {
                format!("{} · {}", p.creator, p.category)
            } else if !p.category.is_empty() {
                p.category.clone()
            } else {
                p.creator.clone()
            };
            let pname_del = p.name.clone();
            let mut item_row = row()
                .key(format!("hp/{}/{}", node.id, p.id))
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(if active { theme.accent_tint() } else { theme.input() })
                .border(1.0, if active { theme.accent() } else { theme.border() })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if pname_chk.to_lowercase().contains("soundshed") {
                        s.client.set_toast(tr("customEffects.cannotHostSoundshedGuitarInside"));
                        return;
                    }

                    s.client.ext.hosted_plugin_errors.remove(&nid);
                    s.client.ext.hosted_plugin_loading_node = nid.clone();
                    s.proto.set_node_resource(&mut s.client, &nid, "plugin", &pid, 0);
                })
                .child(skinned_button(
                    &format!("hp/fav/{}", p.id),
                    theme,
                    &s.assets,
                    if is_fav { ButtonLook::Active } else { ButtonLook::Tool },
                    Some(if is_fav { "ui-heart-filled" } else { "ui-heart" }),
                    None,
                    Some(22.0),
                    20.0,
                    10.0,
                    false,
                    move |s| {
                        s.proto.toggle_hosted_plugin_favorite(&mut s.client, &pid_fav);
                    },
                ))
                .child(
                    text(p.name)
                        .font(theme.ui_font(11.5, 600.0))
                        .color(theme.text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                );

            if !fmt_badge.is_empty() {
                item_row = item_row.child(
                    el().px(5.0)
                        .py(1.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.accent(), 0.14))
                        .border(1.0, set_alpha(theme.accent(), 0.4))
                        .child(text(fmt_badge).font(theme.ui_font(8.5, 700.0)).color(theme.accent())),
                );
            }

            item_row = item_row
                .child(text(meta).font(theme.ui_font(9.5, 500.0)).color(theme.text_muted()))
                .child(skinned_button(
                    &format!("hp/del/{}", p.id),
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
                        s.ask_confirm(
                            tr("tones.deleteLibraryResource"),
                            tr_args("tones.removeFromYourResourceLibrary", &[("rnameDel", &pname_del)]),
                            tr("common.delete"),
                            crate::app_state::ConfirmAction::DeleteLibraryResource(
                                "plugin".to_string(),
                                pid_del.clone(),
                            ),
                        );
                    },
                ));
            list = list.child(item_row);
        }
    }

    let mut card = col().w_full().padding(12.0).gap(10.0).child(fit_row(s, "hp/bar", || {
        row()
            .center_y()
            .gap(6.0)
            .child(
                text(tr("customEffects.hostedPlugin"))
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.text_secondary()),
            )
            .child(
                text(if is_loading {
                    tr_args("customEffects.loading", &[("curName", &cur_name)])
                } else {
                    cur_name
                })
                .font(theme.ui_font(11.5, 600.0))
                .color(theme.accent())
                .truncate()
                .w(0.0)
                .grow(1.0)
                .min_w(90.0),
            )
            .child(skinned_button(
                "hp/browse",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-folder"),
                Some(tr("common.browse3")),
                None,
                26.0,
                10.5,
                is_loading,
                move |s| {
                    s.client.ext.hosted_plugin_errors.remove(&nid_br);
                    s.client.ext.hosted_plugin_loading_node = nid_br.clone();
                    s.proto.browse_node_resource(&nid_br, "plugin", 0);
                },
            ))
            .child(skinned_button(
                "hp/open",
                theme,
                &s.assets,
                ButtonLook::Primary,
                narrow_icon("ui-external"),
                Some(tr("customEffects.openPluginEditor")),
                None,
                26.0,
                10.5,
                cur_id.is_empty() || is_loading,
                move |s| {
                    s.proto.open_hosted_plugin_editor(&nid_open);
                },
            ))
            .child(skinned_button(
                "hp/clr",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-close"),
                None,
                Some(26.0),
                26.0,
                11.0,
                cur_id.is_empty(),
                move |s| {
                    s.client.ext.hosted_plugin_errors.remove(&nid_clr);
                    s.proto.set_node_resource(&mut s.client, &nid_clr, "plugin", "", 0);
                },
            ))
    }));

    if let Some(err_msg) = load_err {
        card = card.child(
            row()
                .w_full()
                .px(8.0)
                .py(5.0)
                .radius(5.0)
                .fill(set_alpha(theme.error(), 0.14))
                .border(1.0, set_alpha(theme.error(), 0.5))
                .child(
                    text(err_msg)
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.error())
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );
    }

    card = card
        .child(
            row()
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
                        .border(1.0, theme.border())
                        .child(
                            rune::text_input(&s.hosted_plugin_search, theme.ui_font(11.5, 500.0))
                                .label(tr("customEffects.filterHostedPlugins"))
                                .help(tr("customEffects.filterHostedPlugins"))
                                .placeholder(tr("customEffects.filterByPluginNameVendor"), theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.hosted_plugin_search),
                        ),
                )
                .child(skinned_button(
                    "hp/favs-only",
                    theme,
                    &s.assets,
                    if favs_only {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some(if favs_only { "ui-heart-filled" } else { "ui-heart" }),
                    Some(tr("common.favourites")),
                    None,
                    28.0,
                    10.0,
                    false,
                    |s| {
                        s.hosted_plugin_favs_only = !s.hosted_plugin_favs_only;
                    },
                )),
        )
        .child(list);
    card = apply_control_box(card, &theme.skin.group, None);
    card
}

// ── 10. NAM Blend Panel (`signalPathBlend.ts`, `BlendMix.cpp`) ─────────────────
