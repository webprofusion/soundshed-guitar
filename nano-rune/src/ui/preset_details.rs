//! Unified Preset Details modal for both Local Presets (Your Presets / Preset Chooser)
//! and Community Presets (Tone Sharing), matching WebView's `preset-details-modal.html`
//! (`detailsModal.ts`, `localDetails.ts`, `itemDetail.ts`, `preset-details.css`).

use crate::app_config;
use crate::app_state::{AppState, DropdownItem, PendingPresetAction};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model::{GraphNode, Preset, PresetScene, SignalGraph, is_mixer_type, is_splitter_type};
use crate::model_ext::{CommunityItem, InstalledToneSharing};
use crate::theme::{Theme, argb, mix, set_alpha};
use crate::ui::chain::ReadOnlyChainOpts;
use crate::ui::chain_strip::build_readonly_strip;
use crate::ui::tones::folder_path_for;
use crate::ui::tones_t3k::format_compact_count;
use crate::ui::widgets::{ButtonLook, dropdown, skinned_button};
use rune::{Cursor, El, ScrollSpec, SurfaceFit, col, el, row, spacer, text};
use serde_json::json;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq)]
enum BadgeKind {
    Accent,
    Category,
    Featured,
    Installed,
    Neutral,
}

struct Badge {
    label: String,
    kind: BadgeKind,
}

struct CreatorInfo {
    display_name: String,
    handle: String,
    avatar_url: String,
    bio: String,
}

struct MetaItem {
    label: String,
    value: String,
}

struct ResourceChip {
    kind: String,
    name: String,
    status: String,
    missing: bool,
}

fn extract_scenes(preset: &Preset) -> Vec<PresetScene> {
    if !preset.scenes.is_empty() {
        return preset
            .scenes
            .iter()
            .enumerate()
            .map(|(i, sc)| PresetScene {
                id: if sc.id.is_empty() {
                    format!("scene-{}", i + 1)
                } else {
                    sc.id.clone()
                },
                title: if sc.title.trim().is_empty() {
                    tr_args("common.scene", &[("index", &(i + 1))])
                } else {
                    sc.title.trim().to_string()
                },
                graph: sc.graph.clone(),
            })
            .collect();
    }

    vec![PresetScene {
        id: "scene-1".to_string(),
        title: tr("presets.scene1").to_string(),
        graph: preset.graph.clone(),
    }]
}

fn count_graph_effects(graph: &SignalGraph) -> usize {
    graph
        .nodes
        .iter()
        .filter(|n| !is_splitter_type(&n.node_type) && !is_mixer_type(&n.node_type))
        .count()
}

fn resource_kind_label(rtype: &str) -> String {
    match rtype.to_ascii_lowercase().as_str() {
        "nam" => "NAM".to_string(),
        "ir" => tr("common.ir").to_string(),
        "wasm" => tr("presets.wasm").to_string(),
        "plugin" => tr("common.plugin").to_string(),
        "" => tr("common.resource").to_string(),
        other => other.to_uppercase(),
    }
}

fn append_preset_derived_meta(meta: &mut Vec<MetaItem>, preset: &Preset, scenes: &[PresetScene]) {
    let graph = scenes.first().map(|sc| &sc.graph).unwrap_or(&preset.graph);
    meta.push(MetaItem {
        label: tr("common.effects").to_string(),
        value: count_graph_effects(graph).to_string(),
    });

    if scenes.len() > 1 {
        meta.push(MetaItem {
            label: tr("common.scenes").to_string(),
            value: scenes.len().to_string(),
        });
    }

    if let Some(peak) = preset.designed_peak_input_dbfs.filter(|v| v.is_finite()) {
        meta.push(MetaItem {
            label: tr("presets.inputTarget").to_string(),
            value: format!("{peak:.1} dBFS"),
        });
    }

    if let Some(globals) = preset
        .raw
        .as_ref()
        .and_then(|r| r.get("globals"))
        .and_then(|g| g.as_object())
    {
        if let Some(trim) = globals
            .get("inputTrim")
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && v.abs() >= 0.05)
        {
            meta.push(MetaItem {
                label: tr("presets.inputTrim").to_string(),
                value: format!("{}{trim:.1} dB", if trim > 0.0 { "+" } else { "" }),
            });
        }

        if let Some(trim) = globals
            .get("outputTrim")
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && v.abs() >= 0.05)
        {
            meta.push(MetaItem {
                label: tr("presets.outputTrim").to_string(),
                value: format!("{}{trim:.1} dB", if trim > 0.0 { "+" } else { "" }),
            });
        }
    }
}

fn collect_resources(
    s: &AppState,
    scenes: &[PresetScene],
    show_missing_badges: bool,
    resource_names: Option<&HashMap<String, String>>,
    blend_names: Option<&HashMap<String, String>>,
    bundled_ids: Option<&HashSet<String>>,
    remote_names: Option<&HashMap<String, String>>,
) -> Vec<ResourceChip> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut seen_display: HashSet<String> = HashSet::new();
    let mut out: Vec<ResourceChip> = Vec::new();

    let mut visit_node = |node: &GraphNode| {
        if let Some(bid) = node.config.get("blendId").map(|v| v.trim()).filter(|v| !v.is_empty()) {
            let key = format!("blend:{bid}");

            if seen.insert(key) {
                let local = s.client.ext.blends.iter().find(|b| b.id == bid);
                let name = local
                    .map(|b| b.name.clone())
                    .filter(|n| !n.is_empty())
                    .or_else(|| blend_names.and_then(|m| m.get(bid)).cloned())
                    .unwrap_or_else(|| bid.to_string());
                let missing = show_missing_badges && local.is_none();
                let status = if local.is_some() {
                    String::new()
                } else if show_missing_badges {
                    tr("common.missing").to_string()
                } else {
                    tr("presets.included").to_string()
                };
                out.push(ResourceChip {
                    kind: tr("common.blend").to_string(),
                    name,
                    status,
                    missing,
                });
            }
        }

        let effect_info = s.client.find_effect_type(&node.node_type);

        for r in &node.resources {
            if r.resource_id.is_empty() && r.file_path.is_empty() {
                continue;
            }

            let rtype = if !r.resource_type.is_empty() {
                r.resource_type.as_str()
            } else {
                effect_info.map(|e| e.resource_type.as_str()).unwrap_or("resource")
            };
            let id = if !r.resource_id.is_empty() {
                r.resource_id.as_str()
            } else {
                r.file_path.as_str()
            };
            let key = format!("{}:{}", rtype.to_lowercase(), id.to_lowercase());

            if !seen.insert(key) {
                continue;
            }

            let lib = if !r.resource_id.is_empty() {
                s.client.find_library_resource(rtype, &r.resource_id)
            } else {
                None
            };
            let name = lib
                .map(|lr| lr.name.clone())
                .filter(|n| !n.is_empty())
                .or_else(|| resource_names.and_then(|m| m.get(id)).cloned())
                .or_else(|| remote_names.and_then(|m| m.get(id)).cloned())
                .or_else(|| {
                    (!r.file_path.is_empty()).then(|| {
                        std::path::Path::new(&r.file_path)
                            .file_stem()
                            .and_then(|st| st.to_str())
                            .unwrap_or(id)
                            .to_string()
                    })
                })
                .unwrap_or_else(|| id.to_string());

            let mut status = String::new();
            let mut missing = false;

            if show_missing_badges {
                if !r.resource_id.is_empty() && lib.is_none_or(|lr| lr.file_missing) {
                    status = tr("common.missing").to_string();
                    missing = true;
                }
            } else if remote_names.is_some_and(|m| m.contains_key(id)) {
                status = if lib.is_some_and(|lr| !lr.file_missing) {
                    tr("presets.inLibrary").to_string()
                } else {
                    "Tone3000".to_string()
                };
            } else if bundled_ids.is_some_and(|set| set.contains(id)) {
                status = tr("presets.bundled").to_string();
            }

            let kind = resource_kind_label(rtype);
            let disp_key = format!("{}:{}", kind.to_lowercase(), name.trim().to_lowercase());

            if !seen_display.insert(disp_key) {
                continue;
            }

            out.push(ResourceChip {
                kind,
                name,
                status,
                missing,
            });
        }
    };

    for sc in scenes {
        for n in &sc.graph.nodes {
            visit_node(n);
        }
    }

    out
}

fn demo_clip_choices(s: &AppState) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = s
        .client
        .demo_clips
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();

    for r in s
        .client
        .ext
        .riffs
        .riffs
        .iter()
        .filter(|r| r.favorite && !r.take_id.is_empty())
    {
        out.push((format!("riff:{}", r.take_id), format!("★ {}", r.title)));
    }

    out
}

fn selected_demo_label(s: &AppState) -> String {
    if let Some(tid) = s.client.active_demo_clip_id.strip_prefix("riff:") {
        s.client
            .ext
            .riffs
            .riffs
            .iter()
            .find(|r| r.take_id == tid)
            .map(|r| format!("★ {}", r.title))
            .unwrap_or_else(|| tr("common.riff").to_string())
    } else {
        s.client
            .demo_clips
            .iter()
            .find(|c| c.id == s.client.active_demo_clip_id)
            .or_else(|| s.client.demo_clips.first())
            .map(|c| c.name.clone())
            .unwrap_or_else(|| tr("app.guitarRiff01").to_string())
    }
}

fn build_demo_audio_controls(
    s: &AppState,
    theme: &Theme,
    key_prefix: &str,
    on_audition: impl Fn(&mut AppState) + 'static,
) -> El {
    let choices = demo_clip_choices(s);

    if choices.is_empty() {
        return el();
    }

    let cur_label = selected_demo_label(s);
    let cur_id = s.client.active_demo_clip_id.clone();
    let items: Vec<DropdownItem> = choices
        .iter()
        .map(|(id, name)| {
            DropdownItem::new(
                name.clone(),
                *id == cur_id || (cur_id.is_empty() && Some(id) == choices.first().map(|(i, _)| i)),
            )
        })
        .collect();
    let ids: Vec<String> = choices.into_iter().map(|(id, _)| id).collect();

    let on_audition = std::rc::Rc::new(on_audition);
    let on_audition_pick = std::rc::Rc::clone(&on_audition);
    let picker = dropdown(
        &format!("{key_prefix}/demo-clip"),
        s,
        theme,
        &cur_label,
        Some(164.0),
        30.0,
        items,
        move |s, idx| {
            if let Some(id) = ids.get(idx).cloned() {
                s.client.active_demo_clip_id = id.clone();
                s.proto
                    .set_app_setting(&mut s.client, app_config::DEMO_AUDIO_SELECTED_ID, json!(id));

                if s.client.demo_playing {
                    s.proto.stop_demo_audio();
                    on_audition_pick(s);
                }
            }
        },
    );

    let playing = s.client.demo_playing;
    let repeat = s.client.demo_repeat;
    row()
        .gap(6.0)
        .center_y()
        .child(
            text(tr_upper("common.demoAudio2"))
                .font(theme.ui_font(10.0, 700.0).tracking(0.5))
                .color(theme.modal_text_muted()),
        )
        .child(picker)
        .child(
            skinned_button(
                &format!("{key_prefix}/demo-play"),
                theme,
                &s.assets,
                if playing { ButtonLook::Active } else { ButtonLook::Edged },
                Some(if playing { "ui-stop" } else { "ui-play" }),
                None,
                Some(30.0),
                30.0,
                11.0,
                false,
                move |s| {
                    if s.client.demo_playing {
                        s.client.demo_playing = false;
                        s.proto.stop_demo_audio();
                    } else {
                        on_audition(s);
                    }
                },
            )
            .help(if playing {
                tr("common.stopDemoAudio")
            } else {
                tr("presets.playDemoAudioThroughThis")
            }),
        )
        .child(
            skinned_button(
                &format!("{key_prefix}/demo-rep"),
                theme,
                &s.assets,
                if repeat { ButtonLook::Active } else { ButtonLook::Edged },
                Some("ui-repeat"),
                None,
                Some(30.0),
                30.0,
                11.0,
                false,
                |s| {
                    let next = !s.client.demo_repeat;
                    s.client.demo_repeat = next;
                    s.proto
                        .set_app_setting(&mut s.client, app_config::NATIVE_UI_DEMO_REPEAT, json!(next));
                },
            )
            .help(tr("common.repeatDemoAudio")),
        )
}

fn render_badge(theme: &Theme, b: &Badge) -> El {
    let (fill, border, uppercase) = match b.kind {
        BadgeKind::Accent => (
            mix(theme.elevated(), theme.accent(), 0.18),
            set_alpha(theme.accent(), 0.45),
            true,
        ),
        BadgeKind::Category => (
            mix(theme.elevated(), theme.accent(), 0.12),
            set_alpha(theme.accent(), 0.34),
            false,
        ),
        BadgeKind::Featured => (
            mix(theme.elevated(), theme.warning(), 0.20),
            set_alpha(theme.warning(), 0.48),
            true,
        ),
        BadgeKind::Installed => (
            mix(theme.elevated(), theme.success(), 0.18),
            set_alpha(theme.success(), 0.45),
            true,
        ),
        BadgeKind::Neutral => (theme.elevated(), theme.modal_border(), true),
    };

    let label = if uppercase {
        b.label.to_uppercase()
    } else {
        b.label.clone()
    };
    let font = if uppercase {
        theme.ui_font(9.5, 700.0).tracking(0.5)
    } else {
        theme.ui_font(10.0, 600.0)
    };
    el().px(8.0)
        .py(2.5)
        .radius(999.0)
        .fill(fill)
        .border(1.0, border)
        .child(text(label).font(font).color(theme.modal_text()))
}

fn render_creator_card(s: &AppState, theme: &Theme, c: &CreatorInfo) -> El {
    let primary = if !c.display_name.is_empty() {
        c.display_name.as_str()
    } else if !c.handle.is_empty() {
        c.handle.as_str()
    } else {
        tr("common.creator")
    };
    let secondary = if !c.display_name.is_empty() && !c.handle.is_empty() && c.display_name != c.handle {
        c.handle.as_str()
    } else {
        ""
    };
    let initial = primary
        .trim_start_matches('@')
        .chars()
        .next()
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());

    let avatar = if !c.avatar_url.is_empty() {
        if let Some(px) = s.assets.remote_image(&c.avatar_url, 68.0) {
            el().size(34.0, 34.0)
                .radius(17.0)
                .clip_rounded(17.0)
                .border(1.0, theme.modal_border())
                .child(el().size(34.0, 34.0).pixels_fit(&px, SurfaceFit::Fill))
        } else {
            el().size(34.0, 34.0)
                .radius(17.0)
                .center()
                .fill(set_alpha(theme.accent(), 0.16))
                .border(1.0, theme.modal_border())
                .child(text(initial).font(theme.ui_font(13.0, 700.0)).color(theme.modal_text()))
        }
    } else {
        el().size(34.0, 34.0)
            .radius(17.0)
            .center()
            .fill(set_alpha(theme.accent(), 0.16))
            .border(1.0, theme.modal_border())
            .child(text(initial).font(theme.ui_font(13.0, 700.0)).color(theme.modal_text()))
    };

    let mut info = col().grow(1.0).min_w(0.0).gap(2.0).child(
        text(primary)
            .font(theme.ui_font(12.5, 600.0))
            .color(theme.modal_text())
            .truncate(),
    );

    if !secondary.is_empty() {
        info = info.child(
            text(secondary)
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.modal_text_muted())
                .truncate(),
        );
    }

    if !c.bio.is_empty() {
        info = info.child(
            text(c.bio.as_str())
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_secondary())
                .w_full()
                .wrap(),
        );
    }

    row()
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(10.0)
        .center_y()
        .radius(8.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, theme.modal_border())
        .child(avatar)
        .child(info)
}

fn render_meta_grid(s: &AppState, theme: &Theme, items: &[MetaItem], modal_w: f32) -> El {
    if items.is_empty() {
        return el();
    }

    let inner_w = (modal_w - 40.0).max(260.0);
    let cols = (((inner_w + 8.0) / 158.0) as usize).clamp(2, if s.is_narrow() { 2 } else { 5 });
    let mut grid = col().w_full().gap(8.0);

    for chunk in items.chunks(cols) {
        let mut r = row().w_full().gap(8.0);

        for item in chunk {
            r = r.child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .px(10.0)
                    .py(8.0)
                    .gap(2.0)
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .help(format!("{}: {}", item.label, item.value))
                    .child(
                        text(item.label.to_uppercase())
                            .font(theme.ui_font(9.5, 600.0).tracking(0.5))
                            .color(theme.modal_text_muted())
                            .truncate(),
                    )
                    .child(
                        text(item.value.as_str())
                            .font(theme.ui_font(12.5, 600.0))
                            .color(theme.modal_text())
                            .wrap(),
                    ),
            );
        }

        for _ in chunk.len()..cols {
            r = r.child(el().grow(1.0).min_w(0.0));
        }

        grid = grid.child(r);
    }

    grid
}

fn render_resources_section(theme: &Theme, entries: &[ResourceChip]) -> El {
    if entries.is_empty() {
        return el();
    }

    let mut chips = row().w_full().gap(8.0).flex_wrap();

    for entry in entries {
        let mut chip = row()
            .px(10.0)
            .py(5.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.modal_bg_raised())
            .border(
                1.0,
                if entry.missing {
                    set_alpha(theme.warning(), 0.65)
                } else {
                    theme.modal_border()
                },
            )
            .help(entry.name.clone())
            .child(
                text(entry.kind.to_uppercase())
                    .font(theme.ui_font(9.5, 700.0).tracking(0.4))
                    .color(theme.modal_text_muted()),
            )
            .child(
                text(entry.name.as_str())
                    .font(theme.ui_font(11.5, 500.0))
                    .color(theme.modal_text()),
            );

        if !entry.status.is_empty() {
            chip = chip.child(
                el().px(6.0)
                    .py(1.5)
                    .radius(999.0)
                    .fill(if entry.missing {
                        mix(theme.elevated(), theme.warning(), 0.22)
                    } else {
                        mix(theme.elevated(), theme.accent(), 0.16)
                    })
                    .child(
                        text(entry.status.as_str())
                            .font(theme.ui_font(9.5, 600.0))
                            .color(if entry.missing {
                                theme.modal_text()
                            } else {
                                theme.modal_text_secondary()
                            }),
                    ),
            );
        }

        chips = chips.child(chip);
    }

    col()
        .w_full()
        .gap(8.0)
        .child(
            text(tr_upper("presets.modelsIrsResources"))
                .font(theme.ui_font(11.0, 700.0).tracking(0.6))
                .color(theme.modal_text_muted()),
        )
        .child(chips)
}

fn render_chain_status_box(theme: &Theme, message: &str, is_error: bool) -> El {
    el().w_full()
        .min_h(112.0)
        .px(16.0)
        .py(20.0)
        .center()
        .radius(10.0)
        .fill(theme.panel())
        .border(1.0, theme.modal_border())
        .child(text(message).font(theme.ui_font(12.5, 500.0)).color(if is_error {
            theme.error()
        } else {
            theme.modal_text_muted()
        }))
}

type SceneSelectFn = Box<dyn Fn(&mut AppState, usize, String)>;

struct ModalSpec<'a> {
    key_prefix: &'a str,
    title: String,
    badges: Vec<Badge>,
    description: String,
    tags: Vec<String>,
    creator: Option<CreatorInfo>,
    moderation_note: String,
    meta: Vec<MetaItem>,
    scenes: Vec<PresetScene>,
    selected_scene_idx: usize,
    chain_loading: bool,
    chain_error: String,
    chain_opts: ReadOnlyChainOpts<'a>,
    resources: Vec<ResourceChip>,
    header_extra: El,
    footer_left: El,
    footer_actions: Vec<El>,
    on_close: Box<dyn Fn(&mut AppState)>,
    on_select_scene: SceneSelectFn,
}

fn render_details_modal(s: &AppState, theme: &Theme, spec: ModalSpec<'_>) -> El {
    let modal_w = s.fit_w(920.0);
    let modal_h = s.fit_h((s.viewport[1] - 48.0).clamp(360.0, 740.0));
    let on_close = std::rc::Rc::new(spec.on_close);
    let on_close_btn = std::rc::Rc::clone(&on_close);
    let on_close_bg = std::rc::Rc::clone(&on_close);
    let on_select_scene = std::rc::Rc::new(spec.on_select_scene);

    let mut badges_row = row().w_full().gap(6.0).flex_wrap();

    for b in &spec.badges {
        badges_row = badges_row.child(render_badge(theme, b));
    }

    let header = row()
        .w_full()
        .px(20.0)
        .py(14.0)
        .gap(12.0)
        .gradient(
            mix(theme.modal_bg_raised(), theme.accent(), 0.10),
            theme.modal_bg_raised(),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(6.0)
                .children((!spec.badges.is_empty()).then_some(badges_row))
                .child(
                    text(spec.title.as_str())
                        .font(theme.title_font(19.0))
                        .color(theme.modal_text())
                        .w_full()
                        .wrap(),
                ),
        )
        .child(row().gap(8.0).center_y().child(spec.header_extra).child(skinned_button(
            &format!("{}/close-x", spec.key_prefix),
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-close"),
            None,
            Some(28.0),
            28.0,
            13.0,
            false,
            move |s| on_close_btn(s),
        )));

    let mut overview = col().w_full().gap(12.0);
    let mut has_overview = false;

    if !spec.description.trim().is_empty() {
        has_overview = true;
        overview = overview.child(
            text(spec.description.trim())
                .font(theme.ui_font(12.5, 400.0))
                .color(theme.modal_text_secondary())
                .w_full()
                .wrap(),
        );
    }

    let clean_tags: Vec<&str> = spec.tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect();

    if !clean_tags.is_empty() {
        has_overview = true;
        let mut tags_row = row().w_full().gap(6.0).flex_wrap();

        for tg in clean_tags {
            tags_row = tags_row.child(
                el().px(9.0)
                    .py(3.0)
                    .radius(999.0)
                    .fill(theme.elevated())
                    .border(1.0, theme.modal_border())
                    .child(
                        text(tg)
                            .font(theme.ui_font(10.5, 500.0))
                            .color(theme.modal_text_secondary()),
                    ),
            );
        }

        overview = overview.child(tags_row);
    }

    if let Some(creator) = &spec.creator {
        has_overview = true;
        overview = overview.child(render_creator_card(s, theme, creator));
    }

    if !spec.moderation_note.trim().is_empty() {
        has_overview = true;
        let note = spec.moderation_note.trim();
        overview = overview.child(
            el().w_full()
                .px(12.0)
                .py(10.0)
                .radius(6.0)
                .fill(mix(theme.modal_bg_raised(), theme.warning(), 0.12))
                .border(1.0, set_alpha(theme.warning(), 0.35))
                .child(
                    text(tr_args("presets.moderatorNote", &[("note", &note)]))
                        .font(theme.ui_font(11.5, 400.0))
                        .color(theme.modal_text())
                        .w_full()
                        .wrap(),
                ),
        );
    }

    if !spec.meta.is_empty() {
        has_overview = true;
        overview = overview.child(render_meta_grid(s, theme, &spec.meta, modal_w));
    }

    // Signal Chain section header + Scene tabs
    let mut chain_header = row()
        .w_full()
        .center_y()
        .gap(10.0)
        .flex_wrap()
        .child(
            text(tr("common.signalChainCaps"))
                .font(theme.ui_font(11.0, 700.0).tracking(0.6))
                .color(theme.modal_text_muted()),
        )
        .child(spacer());

    if spec.scenes.len() > 1 {
        let mut tabs = row().gap(6.0).flex_wrap();

        for (idx, sc) in spec.scenes.iter().enumerate() {
            let active = idx == spec.selected_scene_idx;
            let sid = sc.id.clone();
            let cb = std::rc::Rc::clone(&on_select_scene);
            tabs = tabs.child(
                row()
                    .key(format!("{}/sc/{idx}", spec.key_prefix))
                    .role("button")
                    .focusable(true)
                    .px(10.0)
                    .py(4.0)
                    .radius(999.0)
                    .fill(if active {
                        mix(theme.modal_bg_raised(), theme.accent(), 0.22)
                    } else {
                        theme.modal_bg_raised()
                    })
                    .border(1.0, if active { theme.accent() } else { theme.modal_border() })
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| cb(s, idx, sid.clone()))
                    .child(
                        text(sc.title.as_str())
                            .font(theme.ui_font(10.5, 600.0))
                            .color(if active {
                                theme.modal_text()
                            } else {
                                theme.modal_text_secondary()
                            }),
                    ),
            );
        }

        chain_header = chain_header.child(tabs);
    }

    let chain_stage = if spec.chain_loading {
        render_chain_status_box(theme, tr("presets.loadingSignalChain"), false)
    } else if !spec.chain_error.is_empty() {
        render_chain_status_box(theme, &spec.chain_error, true)
    } else if let Some(sc) = spec.scenes.get(spec.selected_scene_idx).or_else(|| spec.scenes.first()) {
        let scroll_key = format!("{}/chain-scroll/{}", spec.key_prefix, spec.selected_scene_idx);
        build_readonly_strip(s, theme, &sc.graph, &spec.chain_opts, &scroll_key)
    } else {
        render_chain_status_box(theme, tr("presets.signalChainDataUnavailable"), false)
    };

    let chain_section = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(chain_header)
        .child(chain_stage);

    let mut body = col().w_full().min_w(0.0).px(20.0).py(16.0).gap(16.0);

    if has_overview {
        body = body.child(overview);
    }

    body = body.child(chain_section);

    if !spec.resources.is_empty() {
        body = body.child(render_resources_section(theme, &spec.resources));
    }

    let mut footer_right = row().gap(8.0).center_y().flex_wrap();

    for act in spec.footer_actions {
        footer_right = footer_right.child(act);
    }

    let footer = row()
        .w_full()
        .px(20.0)
        .py(12.0)
        .gap(10.0)
        .center_y()
        .flex_wrap()
        .fill(theme.modal_bg_raised())
        .child(spec.footer_left)
        .child(spacer())
        .child(footer_right);

    let card_r = theme.corner(12.0);
    let card = col()
        .key(format!("{}/card", spec.key_prefix))
        .w(modal_w)
        .max_h(modal_h)
        .scroll(ScrollSpec::default())
        .radius(card_r)
        .clip_rounded(card_r)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(body)
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(footer);

    el().key(format!("{}/backdrop", spec.key_prefix))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(move |s: &mut AppState| on_close_bg(s))
        .child(card)
}

/// Local Preset Details modal (`Your Presets > Details` / `Preset Chooser > Details`).
pub fn build_local_preset_details_modal(s: &AppState, theme: &Theme) -> El {
    let Some(pid) = s.preset_details_id.clone() else {
        return el();
    };
    let summary = s.client.find_preset_summary(&pid);
    let hydrated = s
        .client
        .ext
        .inspected_preset
        .as_ref()
        .filter(|p| p.id == pid)
        .or_else(|| s.client.active_preset.as_ref().filter(|p| p.id == pid));

    let title = hydrated
        .map(|p| p.name.trim())
        .filter(|n| !n.is_empty())
        .or_else(|| summary.map(|p| p.name.trim()).filter(|n| !n.is_empty()))
        .unwrap_or(tr("common.untitledPreset"))
        .to_string();
    let category = hydrated
        .map(|p| p.category.trim())
        .filter(|c| !c.is_empty())
        .or_else(|| summary.map(|p| p.category.trim()).filter(|c| !c.is_empty()))
        .unwrap_or("");
    let description = hydrated
        .map(|p| p.description.trim())
        .filter(|d| !d.is_empty())
        .or_else(|| summary.map(|p| p.description.trim()).filter(|d| !d.is_empty()))
        .unwrap_or("")
        .to_string();
    let tags: Vec<String> = hydrated
        .map(|p| p.tags.clone())
        .filter(|t| !t.is_empty())
        .or_else(|| summary.map(|p| p.tags.clone()))
        .unwrap_or_default();

    let is_factory = summary.is_some_and(|p| p.source == "factory");
    let is_active = s.client.active_preset_id == pid;
    let is_fav = s.client.favorite_preset_ids.contains(&pid);
    let is_composite = hydrated
        .and_then(|p| p.raw.as_ref())
        .and_then(|r| r.get("composite"))
        .is_some_and(|v| !v.is_null());

    let mut badges = vec![Badge {
        label: if is_factory {
            tr("presets.factoryPreset")
        } else {
            tr("presets.localPreset")
        }
        .to_string(),
        kind: BadgeKind::Accent,
    }];

    if !category.is_empty() {
        badges.push(Badge {
            label: category.to_string(),
            kind: BadgeKind::Category,
        });
    }

    if is_composite {
        badges.push(Badge {
            label: tr("common.composite3").to_string(),
            kind: BadgeKind::Neutral,
        });
    }

    let mut meta: Vec<MetaItem> = Vec::new();

    if let Some(folder) = folder_path_for(&s.client.ext.preset_folders, &pid) {
        meta.push(MetaItem {
            label: tr("common.folder").to_string(),
            value: folder,
        });
    }

    if let Some(&rating) = s.client.ext.preset_ratings.get(&pid).filter(|&&r| r > 0) {
        let clamped = rating.clamp(1, 5) as usize;
        meta.push(MetaItem {
            label: tr("common.rating").to_string(),
            value: format!("{}{} ({clamped}/5)", "★".repeat(clamped), "☆".repeat(5 - clamped)),
        });
    }

    if is_fav {
        meta.push(MetaItem {
            label: tr("common.favourite").to_string(),
            value: tr("presets.yes").to_string(),
        });
    }

    let origin_handle = hydrated
        .and_then(|p| p.raw.as_ref())
        .and_then(|r| r.get("toneSharingOrigin"))
        .and_then(|o| o.get("creatorHandle"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|h| !h.is_empty());
    let from_tone_sharing = summary
        .is_some_and(|p| !p.tone_sharing_item_id.is_empty() || !p.tone_sharing_pack_id.is_empty())
        || hydrated
            .and_then(|p| p.raw.as_ref())
            .and_then(|r| r.get("toneSharingOrigin"))
            .and_then(|o| o.get("source"))
            .and_then(|v| v.as_str())
            == Some("toneSharingApi");

    if from_tone_sharing {
        meta.push(MetaItem {
            label: tr("common.source").to_string(),
            value: tr("common.toneSharing").to_string(),
        });
    }

    let creator = origin_handle.map(|h| CreatorInfo {
        display_name: String::new(),
        handle: if h.starts_with('@') {
            h.to_string()
        } else {
            format!("@{h}")
        },
        avatar_url: String::new(),
        bio: String::new(),
    });

    let scenes = hydrated.map(extract_scenes).unwrap_or_default();
    let selected_scene_idx = if scenes.is_empty() {
        0
    } else {
        s.preset_details_scene_idx.min(scenes.len() - 1)
    };
    let selected_scene_id = scenes
        .get(selected_scene_idx)
        .map(|sc| sc.id.clone())
        .unwrap_or_default();

    if let Some(p) = hydrated {
        append_preset_derived_meta(&mut meta, p, &scenes);
    }

    let resources = if hydrated.is_some() {
        collect_resources(s, &scenes, true, None, None, None, None)
    } else {
        Vec::new()
    };

    let pid_aud = pid.clone();
    let sc_aud = selected_scene_id.clone();
    let footer_left = build_demo_audio_controls(s, theme, "pdet", move |s| {
        if s.client.active_preset_id != pid_aud {
            s.proto.load_preset_with_scene(&pid_aud, &sc_aud);
        } else if !sc_aud.is_empty() && sc_aud != s.client.active_scene_id {
            s.proto.select_scene(&mut s.client, &sc_aud);
        }

        s.client.demo_playing = true;
        s.proto.play_demo_source(&mut s.client);
    });

    let pid_fav = pid.clone();
    let pid_load = pid.clone();
    let sc_load = selected_scene_id.clone();
    let footer_actions = vec![
        skinned_button(
            "pdet/fav",
            theme,
            &s.assets,
            if is_fav { ButtonLook::Active } else { ButtonLook::Edged },
            Some(if is_fav { "ui-heart-filled" } else { "ui-heart" }),
            Some(if is_fav {
                tr("common.favourited")
            } else {
                tr("common.favourite")
            }),
            None,
            30.0,
            11.0,
            false,
            move |s| s.proto.set_preset_favorite(&mut s.client, &pid_fav, !is_fav),
        ),
        skinned_button(
            "pdet/load",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(if is_active {
                tr("common.loaded")
            } else {
                tr("common.loadPreset")
            }),
            None,
            30.0,
            11.0,
            is_active,
            move |s| {
                s.preset_details_id = None;

                if s.client.active_preset_dirty && s.client.active_preset.is_some() {
                    s.request_preset_action(PendingPresetAction::LoadPresetWithScene(
                        pid_load.clone(),
                        sc_load.clone(),
                    ));
                } else {
                    s.proto.load_preset_with_scene(&pid_load, &sc_load);
                }
            },
        ),
        skinned_button(
            "pdet/close",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.close")),
            None,
            30.0,
            11.0,
            false,
            |s| s.preset_details_id = None,
        ),
    ];

    let inspect_err = s
        .client
        .ext
        .inspected_preset_errors
        .get(&pid)
        .cloned()
        .unwrap_or_default();
    let pid_sc = pid.clone();
    render_details_modal(
        s,
        theme,
        ModalSpec {
            key_prefix: "pdet",
            title,
            badges,
            description,
            tags,
            creator,
            moderation_note: String::new(),
            meta,
            scenes,
            selected_scene_idx,
            chain_loading: hydrated.is_none() && inspect_err.is_empty(),
            chain_error: inspect_err,
            chain_opts: ReadOnlyChainOpts {
                show_missing_badges: true,
                preset_id: &pid,
                resource_names: None,
                blend_names: None,
            },
            resources,
            header_extra: el(),
            footer_left,
            footer_actions,
            on_close: Box::new(|s| s.preset_details_id = None),
            on_select_scene: Box::new(move |s, idx, scene_id| {
                s.preset_details_scene_idx = idx;

                if s.client.active_preset_id == pid_sc {
                    s.proto.select_scene(&mut s.client, &scene_id);
                }
            }),
        },
    )
}

/// Community Preset Details modal (`Tones > Community Presets > Details`).
pub fn build_community_preset_details_modal(s: &AppState, theme: &Theme) -> El {
    let Some(item) = s.client.ext.community_item_detail.clone() else {
        return el();
    };
    let detail = &s.client.ext.community_item_detail_data;
    let detail_matches = detail.item_id == item.id || detail.item_id.is_empty();
    let hydrated = detail_matches.then_some(detail.preset.as_ref()).flatten();

    let installed_lookup = InstalledToneSharing::build(
        s.client.ext.app_settings.get(app_config::TONE_SHARING_INSTALLED_PACKS),
        &s.client.preset_list,
    );
    let is_installed = item.installed || installed_lookup.contains(&item.kind, &item.id);
    let is_previewing =
        !s.client.ext.previewing_community_item_id.is_empty() && s.client.ext.previewing_community_item_id == item.id;
    let is_pack = item.kind.eq_ignore_ascii_case("pack");

    let title = if !item.title.trim().is_empty() {
        item.title.trim().to_string()
    } else {
        tr("common.communityPreset").to_string()
    };
    let description = if !item.description.trim().is_empty() {
        item.description.trim().to_string()
    } else {
        hydrated.map(|p| p.description.trim().to_string()).unwrap_or_default()
    };

    let mut badges = vec![Badge {
        label: tr("common.communityPreset").to_string(),
        kind: BadgeKind::Accent,
    }];

    if item.featured {
        badges.push(Badge {
            label: tr("common.featured").to_string(),
            kind: BadgeKind::Featured,
        });
    }

    if is_installed {
        badges.push(Badge {
            label: tr("common.installed").to_string(),
            kind: BadgeKind::Installed,
        });
    }

    let type_lbl = item.item_type.trim();
    let mut has_cat = false;

    if !type_lbl.is_empty() && !type_lbl.eq_ignore_ascii_case("preset") {
        badges.push(Badge {
            label: type_lbl.to_string(),
            kind: BadgeKind::Category,
        });
        has_cat = true;
    }

    if !has_cat && let Some(cat) = hydrated.map(|p| p.category.trim()).filter(|c| !c.is_empty()) {
        badges.push(Badge {
            label: cat.to_string(),
            kind: BadgeKind::Category,
        });
    }

    let mod_st = item.moderation_status.trim().to_ascii_lowercase();

    if !mod_st.is_empty() && mod_st != "published" && mod_st != "approved" {
        badges.push(Badge {
            label: mod_st.replace('_', " "),
            kind: BadgeKind::Neutral,
        });
    }

    let tags: Vec<String> = item
        .tags
        .iter()
        .filter(|t| !t.trim().is_empty() && !t.trim().eq_ignore_ascii_case("preset"))
        .cloned()
        .collect();

    let handle_fmt = if item.creator_handle.trim().is_empty() {
        String::new()
    } else if item.creator_handle.trim().starts_with('@') {
        item.creator_handle.trim().to_string()
    } else {
        format!("@{}", item.creator_handle.trim())
    };
    let creator = (!item.creator_name.trim().is_empty()
        || !handle_fmt.is_empty()
        || !item.creator_avatar_url.trim().is_empty()
        || !item.creator_bio.trim().is_empty())
    .then(|| CreatorInfo {
        display_name: item.creator_name.trim().to_string(),
        handle: handle_fmt,
        avatar_url: item.creator_avatar_url.trim().to_string(),
        bio: item.creator_bio.trim().to_string(),
    });

    let mut meta: Vec<MetaItem> = Vec::new();

    if item.downloads >= 0 {
        meta.push(MetaItem {
            label: tr("common.downloads2").to_string(),
            value: format_compact_count(item.downloads),
        });
    }

    if item.rating > 0.05 {
        let votes = if item.rating_count > 0 {
            format!(" ({})", format_compact_count(item.rating_count))
        } else {
            String::new()
        };
        meta.push(MetaItem {
            label: tr("common.rating").to_string(),
            value: format!("{:.1} / 5{votes}", item.rating),
        });
    }

    if item.favorites > 0 {
        meta.push(MetaItem {
            label: tr("common.favourites").to_string(),
            value: format_compact_count(item.favorites),
        });
    }

    let scenes = hydrated.map(extract_scenes).unwrap_or_default();
    let selected_scene_idx = if scenes.is_empty() {
        0
    } else {
        s.community_detail_scene_idx.min(scenes.len() - 1)
    };
    let selected_scene_id = scenes
        .get(selected_scene_idx)
        .map(|sc| sc.id.clone())
        .unwrap_or_default();

    if let Some(p) = hydrated {
        append_preset_derived_meta(&mut meta, p, &scenes);
    }

    let resources = if hydrated.is_some() {
        collect_resources(
            s,
            &scenes,
            false,
            Some(&detail.resource_names),
            Some(&detail.blend_names),
            Some(&detail.bundled_resource_ids),
            Some(&detail.remote_resource_names),
        )
    } else {
        Vec::new()
    };

    let iid_share = item.id.clone();
    let header_extra = skinned_button(
        "tsid/share",
        theme,
        &s.assets,
        ButtonLook::Edged,
        Some("ui-share"),
        Some(tr("common.share")),
        None,
        28.0,
        11.0,
        false,
        move |s| {
            let seg = if is_pack { "pack" } else { "item" };
            let url = format!("{}{seg}/{iid_share}", app_config::LINK_TONE_SHARING_SHARE);
            let _ = crate::ui::resource_rows::copy_text_to_clipboard(&url);
            let msg = if is_pack {
                tr("toneSharing.packShareLinkCopied")
            } else {
                tr("toneSharing.shareLinkCopied")
            };
            s.client.set_toast(format!("{msg} — {url}"));
        },
    )
    .help(tr("toneSharing.copyShareLink"));

    let iid_aud = item.id.clone();
    let title_aud = title.clone();
    let sc_aud = selected_scene_id.clone();
    let footer_left = if !is_pack {
        build_demo_audio_controls(s, theme, "tsid", move |s| {
            let already_prev = s.client.ext.previewing_community_item_id == iid_aud
                && s.client
                    .ext
                    .previewing_community_confirmed
                    .as_ref()
                    .is_some_and(|(id, _)| id == &iid_aud);

            if !already_prev {
                s.client.ext.preview_play_demo_pending = Some((iid_aud.clone(), sc_aud.clone()));
                s.start_community_preview(&iid_aud, &title_aud);
            } else {
                if !sc_aud.is_empty() && sc_aud != s.client.active_scene_id {
                    s.proto.select_scene(&mut s.client, &sc_aud);
                }

                s.client.demo_playing = true;
                s.proto.play_demo_source(&mut s.client);
            }
        })
    } else {
        el()
    };

    let iid_prev = item.id.clone();
    let title_prev = title.clone();
    let iid_inst = item.id.clone();
    let title_inst = title.clone();

    let preview_btn = if is_previewing {
        row()
            .key("tsid/prev-stop")
            .role("button")
            .focusable(true)
            .h(30.0)
            .px(12.0)
            .gap(7.0)
            .center_y()
            .radius(6.0)
            .fill(mix(theme.input(), theme.success(), 0.20))
            .border(1.0, theme.success())
            .hover_fill(mix(theme.input(), theme.error(), 0.20))
            .hover_border(theme.error())
            .cursor(Cursor::Pointer)
            .help(tr("presets.stopPreviewAndRestoreYour"))
            .on_press(|s: &mut AppState| s.stop_community_preview())
            .child(el().size(7.0, 7.0).radius(3.5).fill(theme.success()))
            .child(
                text(tr("common.previewingStop"))
                    .font(theme.ui_font(11.0, 600.0))
                    .color(theme.modal_text()),
            )
    } else {
        skinned_button(
            "tsid/prev",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-play"),
            Some(tr("common.preview")),
            None,
            30.0,
            11.0,
            is_pack,
            move |s| {
                s.start_community_preview(&iid_prev, &title_prev);
                s.client
                    .set_toast(tr_args("tones.downloadingPreviewFor", &[("titlePrev", &title_prev)]));
            },
        )
        .help(tr("toneSharing.temporarilyLoadThisPresetWithout"))
    };

    let footer_actions = vec![
        preview_btn,
        skinned_button(
            "tsid/inst",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(if is_installed {
                tr("common.installed")
            } else {
                tr("common.download")
            }),
            None,
            30.0,
            11.0,
            is_installed,
            move |s| {
                s.proto.send(
                    "installCommunityItem",
                    json!({ "itemId": iid_inst, "title": title_inst }),
                );
                s.client
                    .set_toast(tr_args("tones.installing", &[("titleInst", &title_inst)]));
            },
        ),
        skinned_button(
            "tsid/close",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.close")),
            None,
            30.0,
            11.0,
            false,
            |s| {
                s.client.ext.community_item_detail = None;
            },
        ),
    ];

    let iid_sc = item.id.clone();
    render_details_modal(
        s,
        theme,
        ModalSpec {
            key_prefix: "tsid",
            title,
            badges,
            description,
            tags,
            creator,
            moderation_note: item.moderation_note.clone(),
            meta,
            scenes,
            selected_scene_idx,
            chain_loading: detail_matches && detail.loading,
            chain_error: if detail_matches {
                detail.error.clone()
            } else {
                String::new()
            },
            chain_opts: ReadOnlyChainOpts {
                show_missing_badges: false,
                preset_id: "",
                resource_names: detail_matches.then_some(&detail.resource_names),
                blend_names: detail_matches.then_some(&detail.blend_names),
            },
            resources,
            header_extra,
            footer_left,
            footer_actions,
            on_close: Box::new(|s| s.client.ext.community_item_detail = None),
            on_select_scene: Box::new(move |s, idx, scene_id| {
                s.community_detail_scene_idx = idx;

                if !iid_sc.is_empty() && s.client.ext.previewing_community_item_id == iid_sc {
                    s.proto.select_scene(&mut s.client, &scene_id);
                }
            }),
        },
    )
}

/// Builds a `CommunityItem` seed from a pack detail entry so clicking an item inside a
/// Community Pack opens the full Preset Details modal with its mini signal chain.
pub fn community_item_from_pack_entry(
    item_id: &str,
    title: &str,
    description: &str,
    creator_name: &str,
) -> CommunityItem {
    CommunityItem {
        id: item_id.to_string(),
        kind: "preset".to_string(),
        item_type: "preset".to_string(),
        title: title.to_string(),
        description: description.to_string(),
        creator_name: creator_name.to_string(),
        downloads: -1,
        ..Default::default()
    }
}
