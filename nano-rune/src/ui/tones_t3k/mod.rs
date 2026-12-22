mod audio_search;
mod detail;
mod detail_body;
mod discover;
mod search;

pub(crate) use audio_search::build_audio_search_view;
use detail::*;
use discover::*;
use search::*;

use crate::app_config;
use crate::app_state::{AppState, DropdownItem};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model_ext::{Tone3000Creator, Tone3000Tone};
use crate::name_order::compare_names;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::fit_row::{fit_row, narrow_icon};
use crate::ui::side_menu::{tab_strip, with_menu};
use crate::ui::widgets::{ButtonLook, dropdown, icon_el, skinned_button};
use rune::{Color, Cursor, El, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};
use serde_json::json;

pub fn format_compact_count(n: i64) -> String {
    let whole = n.max(0);

    if whole >= 1_000_000 {
        let s = whole as f64 / 1_000_000.0;

        if s >= 10.0 {
            format!("{:.0}M", s)
        } else {
            format!("{:.1}M", s).replace(".0M", "M")
        }
    } else if whole >= 1_000 {
        let s = whole as f64 / 1_000.0;

        if s >= 10.0 {
            format!("{:.0}K", s)
        } else {
            format!("{:.1}K", s).replace(".0K", "K")
        }
    } else {
        whole.to_string()
    }
}

fn format_thousands(n: i64) -> String {
    let s = n.max(0).to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);

    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }

        out.push(c);
    }

    out.chars().rev().collect()
}

pub fn describe_t3k_gear(gear: &str) -> &'static str {
    match gear.trim().to_lowercase().as_str() {
        "amp" => tr("common.amp"),
        "amp-cab" | "full-rig" => tr("common.fullRig"),
        "pedal" => tr("common.pedal"),
        "cab" | "cab-ir" | "ir" => tr("common.cabIr"),
        "space" | "room-ir" => tr("tone3000.roomReverbIr"),
        "outboard" | "preamp" => tr("common.outboard"),
        "" => tr("tone3000.capture"),
        _ => tr("tone3000.capture"),
    }
}

fn describe_t3k_contents(tone: &Tone3000Tone) -> String {
    let is_ir = is_ir_tone(tone);

    if is_ir {
        let c = tone.irs_count.max(tone.models.len()).max(1);
        tr_args("tone3000.irs", &[("count", &c)])
    } else {
        let c = tone.models_count.max(tone.models.len()).max(1);
        tr_args("library.modelCount", &[("count", &c)])
    }
}

fn is_ir_tone(tone: &Tone3000Tone) -> bool {
    tone.format.eq_ignore_ascii_case("ir")
        || tone.category.eq_ignore_ascii_case("ir")
        || tone.gear.eq_ignore_ascii_case("cab")
        || tone.gear.eq_ignore_ascii_case("space")
}

fn tone_initials(title: &str) -> String {
    let mut chars = title
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .map(|c| c.to_ascii_uppercase());

    match (chars.next(), chars.next()) {
        (Some(a), Some(b)) => format!("{a}{b}"),
        (Some(a), None) => a.to_string(),
        _ => "T3".to_string(),
    }
}

fn creator_label(tone: &Tone3000Tone) -> String {
    if !tone.creator_name.trim().is_empty() {
        tone.creator_name.clone()
    } else if !tone.creator.trim().is_empty() {
        tone.creator.clone()
    } else {
        "Tone3000".to_string()
    }
}

fn creator_avatar(s: &AppState, theme: &Theme, avatar_url: &str, name: &str, size: f32) -> El {
    let r = size * 0.5;

    if let Some(px) = s.assets.remote_image(avatar_url, size * 2.0) {
        el().size(size, size)
            .radius(r)
            .clip_rounded(r)
            .border(1.0, set_alpha(theme.text(), 0.16))
            .child(el().size(size, size).pixels_fit(&px, SurfaceFit::Fill))
    } else {
        el().size(size, size)
            .radius(r)
            .center()
            .fill(set_alpha(theme.accent(), 0.22))
            .border(1.0, set_alpha(theme.accent(), 0.45))
            .child(
                text(tone_initials(name))
                    .font(theme.ui_font((size * 0.38).max(8.0), 700.0))
                    .color(theme.text()),
            )
    }
}

/// Precomputed index of owned TONE3000 packs and model keys built once per view rebuild,
/// avoiding O(Cards * FullLibrary) scans.
struct T3kOwnedIndex {
    pack_counts: std::collections::HashMap<String, usize>,
    provider_keys: std::collections::HashSet<String>,
}

impl T3kOwnedIndex {
    fn from_state(s: &AppState) -> Self {
        let mut pack_counts = std::collections::HashMap::new();
        let mut provider_keys = std::collections::HashSet::new();

        for list in s.client.resources.values() {
            for r in list {
                if !r.file_missing && r.provider.eq_ignore_ascii_case("tone3000") {
                    if !r.pack_key.is_empty() {
                        *pack_counts.entry(r.pack_key.clone()).or_insert(0) += 1;
                    }

                    if !r.provider_key.is_empty() {
                        provider_keys.insert(r.provider_key.clone());
                    }
                }
            }
        }

        Self {
            pack_counts,
            provider_keys,
        }
    }

    fn import_status(&self, tone: &Tone3000Tone) -> &'static str {
        let target_pack = format!("tone:{}", tone.id);
        let owned = self.pack_counts.get(&target_pack).copied().unwrap_or(0);

        if owned == 0 {
            return "none";
        }

        let expected = if is_ir_tone(tone) {
            tone.irs_count.max(tone.models.len()).max(1)
        } else {
            tone.models_count.max(tone.models.len()).max(1)
        };

        if owned >= expected { "imported" } else { "partial" }
    }
}

fn open_tone_detail(s: &mut AppState, tone: Tone3000Tone, push_current: bool) {
    if push_current {
        if let Some(prev) = s.client.ext.t3k_selected_tone.take() {
            s.client.ext.t3k_tone_stack.push(prev);
        }
    } else {
        s.client.ext.t3k_tone_stack.clear();
    }

    let tid = tone.id.clone();
    s.tones_t3k_selected_models.clear();

    for m in &tone.models {
        if !m.download_url.is_empty() {
            s.tones_t3k_selected_models.insert(m.id.clone());
        }
    }

    s.t3k_desc_expanded = false;
    s.client.ext.t3k_selected_tone = Some(tone.clone());
    s.client.ext.t3k_models_loading_for = tid.clone();
    s.client.ext.t3k_models_pending.insert(tid.clone(), 2);
    s.proto.fetch_tone3000_models(&tid);
    s.proto.fetch_tone3000_tone_rows(&mut s.client, &tone);
}

fn browse_creator(s: &mut AppState, username: String, label: String) {
    s.client.ext.t3k_selected_tone = None;
    s.client.ext.t3k_tone_stack.clear();
    s.tones_t3k_mode = crate::app_state::T3kMode::Search;
    s.t3k_creator_filter = Some((username.clone(), label));
    s.tones_t3k_search = crate::text_field::TextEdit::new("");
    s.tones_t3k_sort = "downloads-all-time".to_string();
    s.client.ext.t3k_page = 1;
    s.proto
        .fetch_tone3000_with_creator(&mut s.client, "search", "", "downloads-all-time", "all", &username);
}

fn search_for(s: &mut AppState, query: String, gear: String) {
    s.client.ext.t3k_selected_tone = None;
    s.client.ext.t3k_tone_stack.clear();
    s.tones_t3k_mode = crate::app_state::T3kMode::Search;
    s.t3k_creator_filter = None;
    s.tones_t3k_search = crate::text_field::TextEdit::new(&query);

    if !gear.is_empty() {
        s.tones_t3k_category = match gear.as_str() {
            "amp-cab" => "full-rig".to_string(),
            "cab" => "cab-ir".to_string(),
            "space" => "room-ir".to_string(),
            other => other.to_string(),
        };
    }

    s.client.ext.t3k_page = 1;
    let sort = s.tones_t3k_sort.clone();
    let cat = s.tones_t3k_category.clone();
    s.proto
        .fetch_tone3000_with_creator(&mut s.client, "search", &query, &sort, &cat, "");
}

fn compat_node_id(s: &AppState, rt: &str) -> String {
    s.client
        .active_preset
        .as_ref()
        .and_then(|p| {
            p.graph
                .find_node(&s.selected_node_id)
                .filter(|n| {
                    s.client
                        .find_effect_type(&n.node_type)
                        .is_some_and(|e| e.resource_type.eq_ignore_ascii_case(rt))
                })
                .or_else(|| {
                    p.graph.nodes.iter().find(|n| {
                        s.client
                            .find_effect_type(&n.node_type)
                            .is_some_and(|e| e.resource_type.eq_ignore_ascii_case(rt))
                    })
                })
                .map(|n| n.id.clone())
        })
        .unwrap_or_default()
}

pub fn build_tone3000_tab(s: &AppState, theme: &Theme) -> El {
    let in_detail = s.client.ext.t3k_selected_tone.is_some();

    // 1. Brand header row (tones-tone3000.html:5-11)
    let logo = match s.assets.image_sized("images/icons/tone3000-logo.svg", 92.0, 2.0) {
        Some(px) => el().w(84.0).h(14.0).pixels_fit(&px, SurfaceFit::Fit),
        None => text(tr("common.tone3000Caps"))
            .font(theme.ui_font(11.0, 700.0))
            .color(theme.text()),
    };

    let brand_row = row()
        .w_full()
        .px(16.0)
        .pt(10.0)
        .pb(4.0)
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(
            text(tr("common.poweredBy"))
                .font(theme.ui_font(10.5, 500.0))
                .color(theme.text_muted()),
        )
        .child(
            row()
                .key("t3k/powered")
                .px(6.0)
                .py(2.0)
                .gap(4.0)
                .center_y()
                .radius(5.0)
                .hover_fill(set_alpha(theme.text(), 0.06))
                .cursor(Cursor::Pointer)
                .help(tr("common.visitTone3000"))
                .on_press(|s: &mut AppState| s.proto.open_url(app_config::LINK_TONE3000))
                .child(logo),
        )
        .children((s.viewport[0] >= 780.0).then(|| {
            text(tr("tone3000.browseCommunityNamModelsAnd"))
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_muted())
                .truncate()
                .grow(1.0)
                .min_w(0.0)
        }));

    // 2. Persistent Mode Tabs + inline Search Controls (tones-tone3000.html:12-31)
    use crate::app_state::T3kMode;
    let mode_btn = |mode: T3kMode, lbl: &'static str| {
        let active = !in_detail && s.tones_t3k_mode == mode;
        row()
            .key(format!("t3k/mode/{}", mode.as_usize()))
            .role("button")
            .focusable(true)
            .h(30.0)
            .px(12.0)
            .center()
            .radius(6.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                set_alpha(theme.text(), 0.04)
            })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.55)
                } else {
                    theme.border()
                },
            )
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.client.ext.t3k_selected_tone = None;
                s.client.ext.t3k_tone_stack.clear();
                s.tones_t3k_mode = mode;

                match mode {
                    T3kMode::Discover => {
                        s.proto.fetch_tone3000_discover(&mut s.client, false);
                    }
                    T3kMode::Search => {
                        let showing_search = s.client.ext.t3k_request.starts_with("t3k:search:");

                        if (s.client.ext.t3k_tones.is_empty() || !showing_search)
                            && !(s.client.ext.t3k_loading && showing_search)
                        {
                            let q = s.tones_t3k_search.text.clone();
                            let sort = s.tones_t3k_sort.clone();
                            let cat = s.tones_t3k_category.clone();
                            let cr = s
                                .t3k_creator_filter
                                .as_ref()
                                .map(|(u, _)| u.clone())
                                .unwrap_or_default();
                            s.proto
                                .fetch_tone3000_with_creator(&mut s.client, "search", &q, &sort, &cat, &cr);
                        }
                    }
                    T3kMode::Audio => {}
                    T3kMode::Favorites => {
                        s.client.ext.t3k_page = 1;
                        let token_ok = !s
                            .client
                            .ext
                            .setting_str(crate::app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
                            .is_empty()
                            && !s.client.ext.t3k_auth_expired;

                        if token_ok {
                            s.client.ext.t3k_fav_refresh_attempted = false;
                            s.proto
                                .fetch_tone3000_with_creator(&mut s.client, "favorites", "", "popular", "all", "");
                        } else {
                            s.client.ext.t3k_loading = false;
                            s.client.ext.t3k_error.clear();
                            s.client.ext.t3k_tones.clear();
                        }
                    }
                }
            })
            .child(
                text(lbl)
                    .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                    .color(if active { theme.accent() } else { theme.text() }),
            )
    };

    let run_t3k_search = |s: &mut AppState| {
        s.client.ext.t3k_selected_tone = None;
        s.client.ext.t3k_tone_stack.clear();
        s.tones_t3k_mode = T3kMode::Search;
        s.client.ext.t3k_page = 1;
        let q = s.tones_t3k_search.text.clone();
        let sort = s.tones_t3k_sort.clone();
        let cat = s.tones_t3k_category.clone();
        let cr = s
            .t3k_creator_filter
            .as_ref()
            .map(|(u, _)| u.clone())
            .unwrap_or_default();
        s.proto
            .fetch_tone3000_with_creator(&mut s.client, "search", &q, &sort, &cat, &cr);
    };

    let sort_options = [
        ("downloads-all-time", tr("common.mostPopular")),
        ("downloads-weekly", tr("common.trending")),
        ("newest", tr("common.newest")),
        ("relevance", tr("common.bestMatch")),
        ("name-az", tr("common.nameAZ")),
    ];
    let cur_sort_val = if s.tones_t3k_sort == "popular" {
        "downloads-all-time"
    } else {
        s.tones_t3k_sort.as_str()
    };
    let cur_sort_label = sort_options
        .iter()
        .find(|(v, _)| *v == cur_sort_val)
        .map(|(_, l)| *l)
        .unwrap_or(tr("common.mostPopular"));
    let sort_dd = dropdown(
        "t3k/sort-dd",
        s,
        theme,
        cur_sort_label,
        Some(132.0),
        30.0,
        sort_options
            .iter()
            .map(|(v, l)| DropdownItem::new(*l, *v == cur_sort_val))
            .collect(),
        move |s, i| {
            let val = sort_options.get(i).map(|(v, _)| *v).unwrap_or("downloads-all-time");
            s.tones_t3k_sort = val.to_string();
            s.client.ext.t3k_selected_tone = None;
            s.client.ext.t3k_tone_stack.clear();
            s.tones_t3k_mode = T3kMode::Search;
            s.client.ext.t3k_page = 1;

            if val != "name-az" {
                let q = s.tones_t3k_search.text.clone();
                let cat = s.tones_t3k_category.clone();
                let cr = s
                    .t3k_creator_filter
                    .as_ref()
                    .map(|(u, _)| u.clone())
                    .unwrap_or_default();
                s.proto
                    .fetch_tone3000_with_creator(&mut s.client, "search", &q, val, &cat, &cr);
            }
        },
    );

    let arch_options = [
        ("", tr("tone3000.anyArch")),
        ("2", tr("tone3000.a2Latest")),
        ("1", "A1"),
    ];
    let cur_arch = s.client.ext.t3k_arch.as_str();
    let cur_arch_label = arch_options
        .iter()
        .find(|(v, _)| *v == cur_arch)
        .map(|(_, l)| *l)
        .unwrap_or(tr("tone3000.anyArch"));
    let arch_dd = dropdown(
        "t3k/arch-dd",
        s,
        theme,
        cur_arch_label,
        Some(110.0),
        30.0,
        arch_options
            .iter()
            .map(|(v, l)| DropdownItem::new(*l, *v == cur_arch))
            .collect(),
        move |s, i| {
            let val = arch_options.get(i).map(|(v, _)| *v).unwrap_or("");
            s.client.ext.t3k_arch = val.to_string();
            run_t3k_search(s);
        },
    );

    let show_search_controls = in_detail || matches!(s.tones_t3k_mode, T3kMode::Discover | T3kMode::Search);
    let search_controls = if show_search_controls {
        row()
            .grow(1.0)
            .min_w(240.0)
            .gap(6.0)
            .center_y()
            .child(
                row()
                    .w(0.0)
                    .grow(1.0)
                    .min_w(130.0)
                    .h(30.0)
                    .px(10.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(icon_el(&s.assets, "ui-search", 12.0, theme.text_muted()))
                    .child(
                        text_input(&s.tones_t3k_search, theme.ui_font(11.5, 400.0))
                            .single_line()
                            .label(tr("tone3000.searchTone3000"))
                            .placeholder(tr("tone3000.searchTones"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.tones_t3k_search)
                            .on_submit(move |s: &mut AppState, _tx| run_t3k_search(s)),
                    ),
            )
            .child(sort_dd)
            .child(arch_dd)
            .child(skinned_button(
                "t3k/go",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.search")),
                None,
                30.0,
                11.0,
                false,
                move |s| run_t3k_search(s),
            ))
    } else {
        spacer()
    };

    let controls_bar = row()
        .w_full()
        .px(16.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(
            row()
                .gap(5.0)
                .center_y()
                .child(mode_btn(T3kMode::Discover, tr("tone3000.discover")))
                .child(mode_btn(T3kMode::Search, tr("common.search")))
                .child(mode_btn(T3kMode::Audio, tr("common.byAudio")))
                .child(mode_btn(T3kMode::Favorites, tr("common.favourites"))),
        )
        .child(search_controls)
        .child(
            skinned_button(
                "t3k/refresh",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-refresh"),
                None,
                Some(30.0),
                30.0,
                11.0,
                false,
                |s| {
                    if let Some(tone) = s.client.ext.t3k_selected_tone.clone() {
                        s.proto.fetch_tone3000_models(&tone.id);
                        s.proto.fetch_tone3000_tone_rows(&mut s.client, &tone);
                        return;
                    }

                    match s.tones_t3k_mode {
                        T3kMode::Discover => s.proto.fetch_tone3000_discover(&mut s.client, true),
                        T3kMode::Favorites => {
                            s.client.ext.t3k_query_cache.clear();
                            s.proto
                                .fetch_tone3000_with_creator(&mut s.client, "favorites", "", "popular", "all", "");
                        }
                        T3kMode::Audio => {
                            if let Some((t, m)) = s.client.ext.t3k_audio_seed_model.clone() {
                                s.proto.fetch_tone3000_similar_model(&mut s.client, &t, &m);
                            }
                        }
                        T3kMode::Search => {
                            s.client.ext.t3k_query_cache.clear();
                            let q = s.tones_t3k_search.text.clone();
                            let sort = s.tones_t3k_sort.clone();
                            let cat = s.tones_t3k_category.clone();
                            let cr = s
                                .t3k_creator_filter
                                .as_ref()
                                .map(|(u, _)| u.clone())
                                .unwrap_or_default();
                            s.proto
                                .fetch_tone3000_with_creator(&mut s.client, "search", &q, &sort, &cat, &cr);
                        }
                    }
                },
            )
            .help(tr("effects.refreshTone3000Results")),
        );

    let mode_body = if let Some(tone) = &s.client.ext.t3k_selected_tone {
        build_tone_detail_page(s, theme, tone)
    } else {
        match s.tones_t3k_mode {
            T3kMode::Discover => build_discover_view(s, theme),
            T3kMode::Audio => build_audio_search_view(s, theme),
            T3kMode::Search => build_search_view(s, theme, false),
            T3kMode::Favorites => build_search_view(s, theme, true),
        }
    };

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(brand_row)
        .child(controls_bar)
        .child(el().w_full().h(1.0).fill(theme.border()))
        .child(mode_body)
}

// ── Mode 0: Discover (Top-10 Chart + Hero Carousel + Creators Strip) ───────────
