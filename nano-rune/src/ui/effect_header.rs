//! The effect panel's header: the effect's name, its level or DSP readout, and its buttons
//! (`paramsPanel/panel.ts`, `nodeActions.ts`).

use crate::app_config;
use crate::app_state::{AppState, DropdownItem};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::layouts::{LayoutLibraryEntry, available_layouts_for_node};
use crate::model::*;
use crate::text_field::TextEdit;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::effect_dsp::{dsp_status_tiles, toggle_dsp_status};
use crate::ui::layout_switch::layout_switch;
use crate::ui::widgets::{ButtonLook, dropdown, icon_el, skinned_button, toggle_switch, with_midi_learn};
use rune::{Color, Cursor, El, LineCap, SurfaceFit, Tx, canvas_live, col, el, row, text, text_input};

/// The longest name the title field takes; the engine caps a title in bytes as well.
const NODE_TITLE_MAX_LENGTH: usize = 64;

/// Whether this is the chain's input or output, which is no effect: it can't be renamed, and takes
/// the signal as it comes.
pub fn is_boundary(node: &GraphNode) -> bool {
    node.id == INPUT_NODE_ID || node.id == OUTPUT_NODE_ID
}

/// The title a typed name gives a node: none for the automatic name typed back, or nothing when
/// that is what the node has already.
fn retitled(typed: &str, automatic: &str, current: &str) -> Option<String> {
    let typed = typed.trim();
    let next = if typed == automatic { "" } else { typed };
    (next != current.trim()).then(|| next.to_string())
}

fn finish_rename(s: &mut AppState, node_id: &str) {
    if s.effect_rename_node_id.as_deref() != Some(node_id) {
        return;
    }

    s.effect_rename_node_id = None;
    let node = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(node_id));
    let title = node.and_then(|n| {
        let automatic = s.client.node_automatic_name(n);
        retitled(&s.effect_rename_edit.text, &automatic, &n.title)
    });

    if let Some(title) = title {
        s.proto.rename_node(&mut s.client, node_id, &title);
        s.client.active_preset_dirty = true;
    }
}

fn title_field(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let (id_submit, id_blur) = (node.id.clone(), node.id.clone());
    let key = format!("eff/ren-input/{}", node.id);
    let focus_key = key.clone();
    row()
        .h(22.0)
        .w(260.0)
        .px(6.0)
        .center_y()
        .radius(theme.corner(4.0))
        .fill(theme.input())
        .border(1.0, theme.accent())
        .child(
            text_input(&s.effect_rename_edit, theme.ui_font(12.0, 600.0))
                .key(key)
                .single_line()
                .max_len(NODE_TITLE_MAX_LENGTH)
                .label(tr("common.effectName"))
                .help(tr("common.effectName"))
                .placeholder(s.client.node_automatic_name(node), theme.text_muted())
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .autofocus()
                .select_all_on_focus(true)
                .on_layout_tx(move |s: &mut AppState, _r, tx: &mut Tx| {
                    if s.pending_focus_key.as_deref() == Some(focus_key.as_str()) {
                        s.pending_focus_key = None;
                        tx.focus(focus_key.clone(), true);
                    } else {
                        tx.live_only();
                    }
                })
                .on_edit(|s: &mut AppState| &mut s.effect_rename_edit)
                .on_submit(move |s: &mut AppState, _tx| finish_rename(s, &id_submit))
                .on_focus_lost(move |s: &mut AppState, _tx| finish_rename(s, &id_blur))
                .on_input_key(|s: &mut AppState, ev, _tx| {
                    if ev.key == rune::Key::Escape {
                        s.effect_rename_node_id = None;
                        true
                    } else {
                        false
                    }
                }),
        )
}

fn title_row(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    if s.effect_rename_node_id.as_deref() == Some(node.id.as_str()) {
        return title_field(s, node, theme);
    }

    let shown = s.client.node_display_name(node);
    let title = text(&shown)
        .font(theme.title_font(13.5))
        .color(argb(theme.t().effect_shell_title_ink))
        .min_w(0.0)
        .truncate();
    // A renamed node keeps its automatic name to hand, on hover.
    let title = if node.title.trim().is_empty() {
        title
    } else {
        el().key("eff/title")
            .shrink()
            .help(s.client.node_automatic_name(node))
            .child(title)
    };

    let pencil = (!is_boundary(node)).then(|| {
        let id = node.id.clone();
        el().key("eff/ren-btn")
            .size(20.0, 20.0)
            .min_w(20.0)
            .center()
            .radius(4.0)
            .hover_fill(set_alpha(theme.text(), 0.08))
            .cursor(Cursor::Pointer)
            .help(tr("common.rename"))
            .label(tr("effects.renameEffect"))
            .on_press(move |s: &mut AppState| {
                s.effect_rename_node_id = Some(id.clone());
                s.effect_rename_edit = TextEdit::new(&shown);
                s.pending_focus_key = Some(format!("eff/ren-input/{id}"));
            })
            .child(icon_el(&s.assets, "ui-pencil", 12.0, theme.text_muted()))
    });
    // No wider than the room beside the buttons, so that a long name is cut.
    row()
        .min_w(0.0)
        .max_w_frac(1.0)
        .center_y()
        .gap(4.0)
        .child(title)
        .children(pencil)
}

/// A small outlined word, such as the model's architecture.
fn badge(label: &str, color: Color, theme: &Theme) -> El {
    el().px(5.0)
        .py(1.0)
        .radius(3.0)
        .fill(set_alpha(color, 0.18))
        .border(1.0, set_alpha(color, 0.45))
        .child(text(label).font(theme.ui_font(8.0, 700.0)).color(color))
}

/// Whether every model the node plays says what levels it was captured at.
fn is_calibrated(s: &AppState, node: &GraphNode) -> bool {
    let mut models = node
        .resources
        .iter()
        .filter(|r| r.resource_type.eq_ignore_ascii_case("nam") && !r.resource_id.is_empty())
        .peekable();
    models.peek().is_some()
        && models.all(|r| {
            s.client
                .find_library_resource(&r.resource_type, &r.resource_id)
                .is_some_and(|lr| lr.input_level_dbu.is_some() && lr.output_level_dbu.is_some())
        })
}

/// "Effect · Neural FX (NAM)": what the preset files the node under, then the effect's own name.
fn subtitle(s: &AppState, node: &GraphNode, info: &EffectTypeInfo) -> String {
    let mut category = if node.category.trim().is_empty() {
        s.assets.presentation.alias_category(&info.category)
    } else {
        node.category.trim().to_string()
    };

    if category == "fx" {
        category = tr("common.effect").to_string();
    }

    format!("{} · {}", category.replace(['-', '_'], " "), info.name).to_uppercase()
}

/// The thin live level across the header's middle; pressing it shows the DSP readout instead.
fn peak_rail(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    // Reading `levels` rebuilds the page for every level the engine sends, which an old iPad has no
    // time for. Only the tooltip needs it, and iOS 12 has no pointer to show one.
    let levels = if cfg!(all(target_os = "ios", feature = "old-ios")) {
        &s.client.telemetry
    } else {
        s.levels()
    };
    let reading = levels.nodes.get(&node.id).copied().unwrap_or_default();
    let tip = tr_args(
        "effects.nodePeakDbfsHeadroomDb",
        &[
            ("peakDbfs", &format!("{:.1}", reading.peak_db)),
            ("headroomDb", &format!("{:.1}", (-reading.peak_db).max(0.0))),
        ],
    );
    let rail = {
        let (clip, hot, ok) = (theme.error(), theme.warning(), theme.success());
        let id = node.id.clone();
        s.live_levels.shape("eff/peak-rail", &s.client.telemetry, move |t, sh| {
            let reading = t.nodes.get(&id).copied().unwrap_or_default();
            let w = 240.0 * ((reading.peak_db + 48.0) / 48.0).clamp(0.0, 1.0) as f32;
            let sh = sh.view_box(240.0, 4.0);

            if w <= 0.0 {
                return sh;
            }

            let color = if reading.clipped {
                clip
            } else if reading.peak_db > -6.0 {
                hot
            } else {
                ok
            };
            let x1 = (w - 2.0).max(2.0);
            sh.line([2.0, 2.0], [x1, 2.0], 4.0, LineCap::Round, color)
        })
    };
    let id = node.id.clone();
    el().key("eff/peak-rail")
        .grow(1.0)
        .min_w(48.0)
        .h(4.0)
        .radius(2.0)
        .fill(set_alpha(theme.text(), 0.08))
        .cursor(Cursor::Pointer)
        .help(tip)
        .on_press(move |s: &mut AppState| toggle_dsp_status(s, &id))
        .child(canvas_live(&rail).w_full().h(4.0))
}

fn channel_mode_control(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let modes: [(&str, &str); 4] = [
        ("", tr("effects.follow")),
        ("mono", tr("effects.monoSum")),
        ("monoLeft", tr("effects.monoLeft")),
        ("monoRight", tr("effects.monoRight")),
    ];
    let current = modes.iter().position(|(v, _)| *v == node.channel_mode).unwrap_or(0);
    let items = modes
        .iter()
        .enumerate()
        .map(|(i, (_, label))| DropdownItem::new(*label, i == current))
        .collect();
    let id = node.id.clone();
    dropdown(
        "eff/ch-mode",
        s,
        theme,
        modes[current].1,
        None,
        26.0,
        items,
        move |s, idx| {
            if let Some((mode, _)) = modes.get(idx) {
                s.proto.set_node_channel_mode(&mut s.client, &id, mode);
            }
        },
    )
    .help(tr("effects.howThisEffectTakesA"))
}

fn presets_button(s: &AppState, theme: &Theme, icon_only: bool) -> El {
    let look = if s.effect_presets_menu_open {
        ButtonLook::Active
    } else {
        ButtonLook::Edged
    };
    let (icon, label, w, size) = if icon_only {
        (Some("ui-folder"), None, Some(26.0), 13.0)
    } else {
        (None, Some(tr("effects.presets")), None, 11.5)
    };
    skinned_button(
        "eff/presets",
        theme,
        &s.assets,
        look,
        icon,
        label,
        w,
        26.0,
        size,
        false,
        |s| {
            let open = !s.effect_presets_menu_open;
            s.close_all_popovers();
            s.effect_presets_menu_open = open;

            if open {
                s.effect_preset_pick = Default::default();
                s.proto.send("getEffectPresets", serde_json::json!({}));
            }
        },
    )
    .help(tr("effects.factoryAndSavedPresetsFor"))
    // The popover opens under this button, as the WebView's.
    .on_drawn_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
        s.anchor_rects.insert("eff/presets".to_string(), r);
        tx.live_only();
    })
}

/// Opens the composite the node is an instance of, as a chain of its own.
fn edit_composite_button(s: &AppState, node: &GraphNode, theme: &Theme) -> Option<El> {
    let id = node.node_type.strip_prefix("composite:")?.to_string();

    if !s.client.ext.feature_enabled("compositeEffects") {
        return None;
    }

    Some(
        skinned_button(
            "comp/edit-node",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.editComposite")),
            None,
            26.0,
            11.5,
            false,
            move |s| {
                s.request_preset_action(crate::app_state::PendingPresetAction::EditComposite(id.clone(), false));
            },
        )
        .help(tr("effects.openThisCompositeEffectAs")),
    )
}

/// The way back to the signal chain, where the effect's controls have taken its place.
pub fn back_to_chain(s: &AppState, theme: &Theme) -> Option<El> {
    s.on_effect_sub_view().then(|| {
        let named = s.viewport[0] >= 440.0;
        skinned_button(
            "eff/back",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-chevron-left"),
            named.then(|| tr("app.chain")),
            (!named).then_some(30.0),
            30.0,
            12.0,
            false,
            |s| s.page = crate::model::Page::Chain,
        )
        .help(tr("app.backToSignalChain"))
        .label(tr("app.backToSignalChain"))
    })
}

pub fn build_effect_header(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    active_layout: Option<&LayoutLibraryEntry>,
    header_thumb: Option<rune::Pixels>,
    theme: &Theme,
) -> El {
    let narrow = s.viewport[0] < 700.0;
    let phone = s.viewport[0] < 440.0;
    // The engine always runs the two ends of the chain, whatever they say.
    let (led, glow) = if node.enabled || is_boundary(node) {
        (theme.error(), set_alpha(theme.error(), 0.72))
    } else {
        (set_alpha(theme.text_muted(), 0.3), Color::TRANSPARENT)
    };
    let arch = s.client.node_arch_badge(node);
    let arch_color = if arch == "A2" { theme.success() } else { theme.accent() };

    let identity = row()
        .center_y()
        .gap(8.0)
        .shrink()
        .children(back_to_chain(s, theme))
        .child(
            el().size(9.0, 9.0)
                .min_w(9.0)
                .radius(4.5)
                .fill(led)
                .shadow(0.0, 7.0, glow),
        )
        .children(header_thumb.map(|px| {
            el().size(34.0, 34.0)
                .min_w(34.0)
                .radius(5.0)
                .clip_rounded(5.0)
                .border(1.0, theme.border())
                .child(el().size(34.0, 34.0).pixels_fit(&px, SurfaceFit::Fill))
        }))
        .child(
            col().shrink().gap(2.0).child(title_row(s, node, theme)).child(
                row()
                    .min_w(0.0)
                    .max_w_frac(1.0)
                    .center_y()
                    .gap(6.0)
                    .child(
                        text(subtitle(s, node, info))
                            .font(theme.ui_font(9.5, 600.0).tracking(0.8))
                            .color(theme.text_muted())
                            .min_w(0.0)
                            .truncate(),
                    )
                    .children(
                        (!arch.is_empty())
                            .then(|| badge(&arch, arch_color, theme).help(tr("effects.loadedModelArchitecture"))),
                    ),
            ),
        );

    let id_dsp = node.id.clone();
    let mut buttons = row().center_y().gap(if phone { 4.0 } else { 7.0 }).child(
        skinned_button(
            "eff/dsp-drawer",
            theme,
            &s.assets,
            if s.effect_dsp_drawer_open {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            Some("ui-gauge"),
            None,
            Some(26.0),
            26.0,
            14.0,
            false,
            move |s| toggle_dsp_status(s, &id_dsp),
        )
        .help(tr(if s.effect_dsp_drawer_open {
            "effects.hideDspStatus"
        } else {
            "effects.showDspStatus"
        })),
    );

    buttons = buttons.children(edit_composite_button(s, node, theme));

    let ends = is_boundary(node);

    if !info.parameters.is_empty() && !ends {
        buttons = buttons.child(presets_button(s, theme, phone));
    }

    if is_calibrated(s, node) {
        buttons = buttons.child(badge(tr_upper("effects.calibrated"), theme.success(), theme));
    }

    let channels_shown = s.client.ext.setting_bool(
        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL,
        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL_DEFAULT,
    );

    if channels_shown && !ends {
        buttons = buttons.child(channel_mode_control(s, node, theme));
    }

    let id_on = node.id.clone();
    let enabled = node.enabled;
    // The ends have none. Nor have a splitter and a mixer, unless a preset holds one that is off:
    // that needs a way back on.
    let carries_signal = matches!(node.effect_kind(), EffectKind::Splitter | EffectKind::Mixer);
    let switched = !ends && (!carries_signal || !enabled);
    buttons = buttons.children(switched.then(|| {
        with_midi_learn(
            toggle_switch(&format!("eff/on/{}", node.id), theme, enabled, true, move |s| {
                s.proto.set_node_bypassed(&mut s.client, &id_on, enabled);
            })
            .help(tr(if enabled {
                "effects.bypassEffect"
            } else {
                "effects.enableEffect"
            })),
            crate::midi_address::node_enabled_address(&s.client, node),
            tr_args("midi.onOff", &[("effectLabel", &s.client.node_display_name(node))]),
        )
    }));

    let has_layouts = !available_layouts_for_node(&s.client.ext.layout_library, node).is_empty();

    if has_layouts || s.client.ext.feature_enabled("effectLayouts") {
        buttons = buttons.child(layout_switch(s, node, active_layout, theme));
    }

    let middle = if s.effect_dsp_drawer_open {
        dsp_status_tiles(s, node, theme)
    } else {
        peak_rail(s, node, theme)
    };
    let bar = row().w_full().center_y().gap(if phone { 6.0 } else { 10.0 });

    if !narrow {
        return bar.child(identity).child(middle).child(buttons);
    }

    // No room beside the buttons: the readout goes on a line of its own, and the level goes.
    col()
        .w_full()
        .gap(6.0)
        .child(bar.child(identity.grow(1.0)).child(buttons))
        .children(s.effect_dsp_drawer_open.then(|| row().w_full().child(middle)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_name_is_sent() {
        assert_eq!(retitled("Lead", "Amp 1", ""), Some("Lead".to_string()));
        assert_eq!(retitled(" Amp 1 ", "Amp 1", ""), None);
        assert_eq!(retitled("Amp 1", "Amp 1", "Lead"), Some(String::new()));
        assert_eq!(retitled("", "Amp 1", "Lead"), Some(String::new()));
        assert_eq!(retitled("Lead", "Amp 1", "Lead"), None);
    }
}
