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

fn build_discover_view(s: &AppState, theme: &Theme) -> El {
    let trending = &s.client.ext.t3k_discover_tones;
    let creators = &s.client.ext.t3k_discover_creators;

    if s.client.ext.t3k_discover_loading && trending.is_empty() {
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(24.0)
            .center()
            .gap(8.0)
            .child(
                text(tr("tone3000.discoveringPopularTone3000Captures"))
                    .font(theme.ui_font(13.0, 500.0))
                    .color(theme.text_muted()),
            );
    }

    if !s.client.ext.t3k_discover_error.is_empty() && trending.is_empty() {
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(24.0)
            .items_center()
            .justify_center()
            .gap(10.0)
            .child(
                text(tr_args(
                    "tone3000.couldNotLoadTone3000Discover",
                    &[("error", &s.client.ext.t3k_discover_error)],
                ))
                .font(theme.ui_font(12.5, 600.0))
                .color(theme.warning()),
            )
            .child(skinned_button(
                "t3k/disc-retry",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-refresh"),
                Some(tr("common.retry")),
                None,
                30.0,
                11.5,
                false,
                |s| {
                    s.proto.fetch_tone3000_discover(&mut s.client, true);
                },
            ));
    }

    if trending.is_empty() {
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(24.0)
            .items_center()
            .justify_center()
            .gap(10.0)
            .child(
                text(tr("tone3000.discoverTrendingNamCapturesIrs"))
                    .font(theme.ui_font(12.5, 500.0))
                    .color(theme.text_secondary()),
            )
            .child(skinned_button(
                "t3k/disc-load",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("tone3000.loadDiscover")),
                None,
                30.0,
                11.5,
                false,
                |s| {
                    s.proto.fetch_tone3000_discover(&mut s.client, true);
                },
            ));
    }

    let hero_idx = s.t3k_discover_hero_idx.min(trending.len().saturating_sub(1));
    let hero_tone = &trending[hero_idx];
    let signed_in = !s
        .client
        .ext
        .setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
        .is_empty();

    // Left: Top-10 Popular Captures Chart
    let mut chart_list = col().w_full().gap(2.0);

    for (idx, tone) in trending.iter().take(10).enumerate() {
        let active = idx == hero_idx;
        let thumb_px = s.assets.remote_image(&tone.thumbnail_url, 96.0);
        let thumb = if let Some(px) = thumb_px {
            el().size(34.0, 34.0)
                .radius(6.0)
                .clip_rounded(6.0)
                .child(el().size(34.0, 34.0).pixels_fit(&px, SurfaceFit::Fill))
        } else {
            el().size(34.0, 34.0)
                .radius(6.0)
                .center()
                .fill(set_alpha(theme.text(), 0.08))
                .child(
                    text(tone_initials(&tone.title))
                        .font(theme.ui_font(10.0, 700.0))
                        .color(theme.text_muted()),
                )
        };
        let tone_open = tone.clone();
        let is_fav_row = s.client.ext.t3k_favorites_ids.contains(&tone.id);
        chart_list = chart_list.child(
            row()
                .key(format!("t3k/chart/{idx}"))
                .w_full()
                .h(44.0)
                .px(8.0)
                .gap(8.0)
                .center_y()
                .radius(7.0)
                .fill(if active {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if active {
                        set_alpha(theme.accent(), 0.65)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(set_alpha(theme.text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if s.t3k_discover_hero_idx == idx {
                        open_tone_detail(s, tone_open.clone(), false);
                    } else {
                        s.t3k_discover_hero_idx = idx;
                    }
                })
                .child(
                    el().w(18.0).center().child(
                        text(format!("{}", idx + 1))
                            .font(theme.ui_font(11.0, 700.0))
                            .color(if active { theme.accent() } else { theme.text_muted() }),
                    ),
                )
                .child(thumb)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(tone.title.as_str())
                                .font(theme.ui_font(11.5, 600.0))
                                .color(theme.text())
                                .truncate(),
                        )
                        .child(
                            text(creator_label(tone))
                                .font(theme.ui_font(9.5, 500.0))
                                .color(theme.text_muted())
                                .truncate(),
                        ),
                )
                .children(is_fav_row.then(|| icon_el(&s.assets, "ui-heart-filled", 11.0, theme.preset_favorite())))
                .child(
                    text(format!("↓ {}", format_compact_count(tone.downloads)))
                        .font(theme.ui_font(10.0, 600.0))
                        .color(theme.text_secondary()),
                ),
        );
    }

    let stack_discover = s.viewport[0] < 900.0;
    let chart_card = col()
        .w(if stack_discover { f32::INFINITY } else { 340.0 })
        .padding(12.0)
        .gap(8.0)
        .radius(12.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            col()
                .w_full()
                .gap(2.0)
                .child(
                    text(tr("common.popularCaptures"))
                        .font(theme.title_font(14.5))
                        .color(theme.text()),
                )
                .child(
                    text(tr("tone3000.theMostDownloadedCapturesRight"))
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.text_muted()),
                ),
        )
        .child(chart_list)
        .child(
            row().w_full().pt(2.0).child(
                el().key("t3k/chart-more")
                    .px(6.0)
                    .py(4.0)
                    .radius(5.0)
                    .hover_fill(set_alpha(theme.accent(), 0.12))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut AppState| {
                        s.tones_t3k_mode = crate::app_state::T3kMode::Search;
                        s.t3k_creator_filter = None;
                        s.tones_t3k_sort = "downloads-weekly".to_string();
                        s.tones_t3k_category = "all".to_string();
                        s.tones_t3k_search = crate::text_field::TextEdit::new("");
                        s.client.ext.t3k_page = 1;
                        s.proto
                            .fetch_tone3000_with_creator(&mut s.client, "search", "", "downloads-weekly", "all", "");
                    })
                    .child(
                        text(tr("tone3000.popularInEachCategory"))
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.accent()),
                    ),
            ),
        );

    // Right: Full-bleed Hero Showcase Carousel
    let hero_h = 460.0;
    let hero_bg = if let Some(px) = s.assets.remote_image(&hero_tone.thumbnail_url, 720.0) {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(hero_h)
            .pixels_fit(&px, SurfaceFit::Fill)
    } else {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(hero_h)
            .center()
            .fill(set_alpha(theme.accent(), 0.14))
            .child(
                text(tone_initials(&hero_tone.title))
                    .font(theme.title_font(72.0))
                    .color(set_alpha(theme.text(), 0.14)),
            )
    };
    // Dark scrim gradient from subtle top to rich opaque bottom for crisp legible text over any photo
    let hero_scrim = el()
        .absolute(0.0, 0.0)
        .w_full()
        .h(hero_h)
        .gradient(argb(0x440B0C10), argb(0xF50B0C10));

    let total_slides = trending.len().min(10);
    let mut dots = row().gap(5.0).center_y();

    for i in 0..total_slides {
        let active = i == hero_idx;
        dots = dots.child(
            el().key(format!("t3k/hero-dot/{i}"))
                .w(if active { 18.0 } else { 7.0 })
                .h(7.0)
                .radius(4.0)
                .fill(if active { theme.accent() } else { argb(0x66FFFFFF) })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.t3k_discover_hero_idx = i),
        );
    }

    let owned_index = T3kOwnedIndex::from_state(s);
    let hero_lib_status = owned_index.import_status(hero_tone);
    let hero_fav = s.client.ext.t3k_favorites_ids.contains(&hero_tone.id);
    let hero_open = hero_tone.clone();
    let hero_imp = hero_tone.clone();
    let hero_cr_user = hero_tone.creator.clone();
    let hero_cr_label = creator_label(hero_tone);
    let hero_fav_id = hero_tone.id.clone();

    let hero_top_controls = row()
        .w_full()
        .center_y()
        .child(
            el().px(9.0)
                .py(4.0)
                .radius(12.0)
                .fill(argb(0xAA0B0C10))
                .border(1.0, argb(0x44FFFFFF))
                .child(
                    text(tr_args("tone3000.trending", &[("heroIdx", &(hero_idx + 1))]))
                        .font(theme.ui_font(10.5, 700.0))
                        .color(theme.accent()),
                ),
        )
        .child(spacer())
        .child(
            row()
                .gap(6.0)
                .child(
                    el().key("t3k/hero-prev")
                        .size(28.0, 28.0)
                        .radius(14.0)
                        .center()
                        .fill(argb(0x990B0C10))
                        .border(1.0, argb(0x44FFFFFF))
                        .hover_fill(argb(0xCC0B0C10))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            if total_slides > 0 {
                                s.t3k_discover_hero_idx = (s.t3k_discover_hero_idx + total_slides - 1) % total_slides;
                            }
                        })
                        .child(icon_el(&s.assets, "ui-chevron-left", 13.0, argb(0xFFFFFFFF))),
                )
                .child(
                    el().key("t3k/hero-next")
                        .size(28.0, 28.0)
                        .radius(14.0)
                        .center()
                        .fill(argb(0x990B0C10))
                        .border(1.0, argb(0x44FFFFFF))
                        .hover_fill(argb(0xCC0B0C10))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            if total_slides > 0 {
                                s.t3k_discover_hero_idx = (s.t3k_discover_hero_idx + 1) % total_slides;
                            }
                        })
                        .child(icon_el(&s.assets, "ui-chevron-right", 13.0, argb(0xFFFFFFFF))),
                ),
        );

    let mut hero_actions = row()
        .gap(8.0)
        .center_y()
        .child(skinned_button(
            "t3k/hero-details",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.details")),
            None,
            32.0,
            11.5,
            false,
            move |s| {
                open_tone_detail(s, hero_open.clone(), false);
            },
        ))
        .child(skinned_button(
            "t3k/hero-import",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-download"),
            Some(if hero_lib_status == "none" {
                tr("common.import2")
            } else {
                tr("common.reImport")
            }),
            None,
            32.0,
            11.5,
            false,
            move |s| {
                // Open detail page so user sees models & imports immediately (or import all if models already fetched)
                if hero_imp.models.is_empty() {
                    open_tone_detail(s, hero_imp.clone(), false);
                } else {
                    let rt = if is_ir_tone(&hero_imp) { "ir" } else { "nam" };
                    let mut queued = 0usize;

                    for m in &hero_imp.models {
                        if !m.download_url.is_empty() {
                            s.proto.send(
                                "importRemoteResource",
                                crate::model_ext::tone3000_import_request(
                                    &hero_imp,
                                    m,
                                    rt,
                                    &format!("t3k-imp-{}", m.id),
                                ),
                            );
                            queued += 1;
                        }
                    }

                    s.client.set_toast(tr_args(
                        "tone3000.importingCapturesFrom",
                        &[("count", &queued), ("title", &hero_imp.title)],
                    ));
                }
            },
        ));

    if signed_in {
        hero_actions = hero_actions.child(skinned_button(
            "t3k/hero-fav",
            theme,
            &s.assets,
            if hero_fav {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some(if hero_fav { "ui-heart-filled" } else { "ui-heart" }),
            Some(if hero_fav {
                tr("common.favourited")
            } else {
                tr("common.favourite")
            }),
            None,
            32.0,
            11.0,
            s.client.ext.t3k_favorites_pending.contains(&hero_tone.id),
            move |s| s.proto.toggle_tone3000_favorite(&mut s.client, &hero_fav_id),
        ));
    }

    let hero_overlay = col()
        .w_full()
        .h(hero_h)
        .padding(20.0)
        .gap(10.0)
        .child(hero_top_controls)
        .child(spacer())
        .child(
            text(hero_tone.title.as_str())
                .font(theme.title_font(22.0))
                .color(argb(0xFFFFFFFF))
                .w_full()
                .wrap(),
        )
        .child(
            row()
                .gap(7.0)
                .center_y()
                .child(creator_avatar(
                    s,
                    theme,
                    &hero_tone.creator_avatar_url,
                    &hero_cr_label,
                    22.0,
                ))
                .child(text("by").font(theme.ui_font(11.5, 400.0)).color(argb(0xB8FFFFFF)))
                .child(
                    row()
                        .key("t3k/hero-creator")
                        .gap(4.0)
                        .center_y()
                        .px(6.0)
                        .py(2.0)
                        .radius(5.0)
                        .hover_fill(argb(0x28FFFFFF))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            browse_creator(s, hero_cr_user.clone(), hero_cr_label.clone())
                        })
                        .child(
                            text(creator_label(hero_tone))
                                .font(theme.ui_font(12.0, 600.0))
                                .color(argb(0xFFFFFFFF)),
                        )
                        .child(if hero_tone.creator_verified {
                            icon_el(&s.assets, "ui-verified", 12.0, theme.accent())
                        } else {
                            el()
                        }),
                ),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .child(
                    text(format!(
                        "{} · {}",
                        describe_t3k_contents(hero_tone),
                        describe_t3k_gear(&hero_tone.gear)
                    ))
                    .font(theme.ui_font(11.5, 500.0))
                    .color(argb(0xD8FFFFFF)),
                )
                .child(if !hero_tone.architecture.is_empty() {
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.accent(), 0.28))
                        .child(
                            text(hero_tone.architecture.as_str())
                                .font(theme.ui_font(9.5, 700.0))
                                .color(argb(0xFFFFFFFF)),
                        )
                } else {
                    el()
                })
                .child(if hero_lib_status != "none" {
                    el().px(7.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.success(), 0.25))
                        .border(1.0, set_alpha(theme.success(), 0.6))
                        .child(
                            text(if hero_lib_status == "imported" {
                                format!("✓ {}", tr("common.inLibrary"))
                            } else {
                                tr("common.partlyImported").to_string()
                            })
                            .font(theme.ui_font(9.5, 700.0))
                            .color(argb(0xFFFFFFFF)),
                        )
                } else {
                    el()
                }),
        )
        .child(
            row()
                .gap(16.0)
                .center_y()
                .child(
                    text(tr_args(
                        "tone3000.downloads2",
                        &[("downloads", &format_thousands(hero_tone.downloads))],
                    ))
                    .font(theme.ui_font(11.5, 600.0))
                    .color(argb(0xE8FFFFFF)),
                )
                .child(
                    text(tr_args(
                        "tone3000.favourites2",
                        &[("favorites", &format_thousands(hero_tone.favorites))],
                    ))
                    .font(theme.ui_font(11.5, 600.0))
                    .color(argb(0xE8FFFFFF)),
                ),
        )
        .child(
            row()
                .w_full()
                .pt(4.0)
                .center_y()
                .child(hero_actions)
                .child(spacer())
                .child(dots),
        );

    let hero_card = el()
        .w(if stack_discover { f32::INFINITY } else { 0.0 })
        .grow(if stack_discover { 0.0 } else { 1.0 })
        .min_w(0.0)
        .h(hero_h)
        .radius(12.0)
        .clip_rounded(12.0)
        .border(1.0, theme.border())
        .child(hero_bg)
        .child(hero_scrim)
        .child(hero_overlay);

    // Bottom: Horizontally scrollable Creators Strip
    let mut creators_section = col().w_full().gap(10.0);
    let visible_creators: Vec<&Tone3000Creator> = creators.iter().filter(|c| !c.username.is_empty()).collect();

    creators_section = creators_section.child(
        col()
            .w_full()
            .gap(2.0)
            .child(
                text(tr("common.creators"))
                    .font(theme.title_font(15.0))
                    .color(theme.text()),
            )
            .child(
                text(tr("tone3000.whoIsBehindTheMost"))
                    .font(theme.ui_font(11.0, 400.0))
                    .color(theme.text_muted()),
            ),
    );

    if visible_creators.is_empty() {
        creators_section = creators_section.child(
            text(if s.client.ext.t3k_creators_failed {
                tr("tone3000.creatorsCouldNotBeLoaded")
            } else {
                tr("tone3000.loadingTopCreators")
            })
            .font(theme.ui_font(11.5, 400.0))
            .color(theme.text_muted()),
        );
    } else {
        let mut cr_row = row().w_full().gap(10.0).scroll_x();

        for c in &visible_creators {
            let uname = c.username.clone();
            let lbl = c.name.clone();
            let bio_tip = if c.bio.is_empty() {
                tr_args("common.tonesBy", &[("label", &c.name)])
            } else {
                c.bio.clone()
            };
            cr_row = cr_row.child(
                col()
                    .key(format!("t3k/creator/{}", c.username))
                    .w(156.0)
                    .padding(12.0)
                    .gap(6.0)
                    .items_center()
                    .radius(10.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .help(bio_tip)
                    .on_press(move |s: &mut AppState| browse_creator(s, uname.clone(), lbl.clone()))
                    .child(creator_avatar(s, theme, &c.avatar_url, &c.name, 48.0))
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                text(c.name.as_str())
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text())
                                    .truncate(),
                            )
                            .child(if c.verified {
                                icon_el(&s.assets, "ui-verified", 12.0, theme.accent())
                            } else {
                                el()
                            }),
                    )
                    .child(
                        text(tr_args(
                            "tone3000.tones",
                            &[("count", &format_thousands(c.tones_count))],
                        ))
                        .font(theme.ui_font(10.0, 500.0))
                        .color(theme.text_muted()),
                    )
                    .child(
                        text(format!("↓ {}", format_compact_count(c.downloads_count)))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.text_secondary()),
                    ),
            );
        }

        creators_section = creators_section.child(cr_row);
    }

    let top_stage = if stack_discover {
        col().w_full().gap(14.0).child(hero_card).child(chart_card)
    } else {
        row()
            .w_full()
            .gap(14.0)
            .items_start()
            .child(chart_card)
            .child(hero_card)
    };

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(16.0)
        .gap(18.0)
        .child(top_stage)
        .child(creators_section)
}

// ── Mode 1 & 3: Search / Favourites ────────────────────────────────────────────

fn build_search_view(s: &AppState, theme: &Theme, favorites_mode: bool) -> El {
    let has_creator = s.t3k_creator_filter.is_some();
    let show_sidebar = !favorites_mode && !has_creator;
    let signed_in = !s
        .client
        .ext
        .setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
        .is_empty();

    // WebView category order (tone3000Browser.ts)
    let cats = [
        ("all", tr("common.allGear")),
        ("pedal", tr("common.pedalsFx")),
        ("outboard", tr("common.preamps")),
        ("amp", tr("common.amps")),
        ("full-rig", tr("common.fullRigs")),
        ("cab-ir", tr("common.cabIrs")),
        ("room-ir", tr("tone3000.roomReverbIrs")),
    ];
    let above = !s.is_wide();
    let mut tabs = Vec::new();

    for (cid, cname) in cats {
        let active = s.tones_t3k_category == cid;
        let tab = row()
            .key(format!("t3k/cat/{cid}"))
            .h(28.0)
            .px(10.0)
            .center_y()
            .radius(6.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_t3k_category = cid.to_string();
                s.client.ext.t3k_page = 1;
                let q = s.tones_t3k_search.text.clone();
                let sort = s.tones_t3k_sort.clone();
                s.proto
                    .fetch_tone3000_with_creator(&mut s.client, "search", &q, &sort, cid, "");
            })
            .child(
                text(cname)
                    .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                    .color(if active { theme.accent() } else { theme.text() }),
            );
        tabs.push(if above { tab } else { tab.w_full() });
    }

    let menu = if above {
        col().w_full().px(10.0).py(6.0).fill(theme.surface()).child(tab_strip(
            "t3k/cats",
            format!("t3k/cat/{}", s.tones_t3k_category),
            tabs,
        ))
    } else {
        col()
            .w(168.0)
            .h_full()
            .padding(10.0)
            .gap(3.0)
            .fill(theme.surface())
            .child(
                text(tr("tone3000.gearCategory"))
                    .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                    .color(theme.text_muted())
                    .px(8.0)
                    .py(4.0),
            )
            .children(tabs)
    };

    let creator_chip = if let Some((_, label)) = &s.t3k_creator_filter {
        if !favorites_mode {
            row().gap(6.0).center_y().child(
                row()
                    .px(10.0)
                    .py(4.0)
                    .gap(6.0)
                    .center_y()
                    .radius(14.0)
                    .fill(theme.accent_tint())
                    .border(1.0, set_alpha(theme.accent(), 0.5))
                    .child(
                        text(tr_args("common.tonesBy", &[("label", &label)]))
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.accent()),
                    )
                    .child(
                        el().key("t3k/clear-creator")
                            .size(18.0, 18.0)
                            .radius(9.0)
                            .center()
                            .hover_fill(set_alpha(theme.accent(), 0.2))
                            .cursor(Cursor::Pointer)
                            .on_press(|s: &mut AppState| {
                                s.t3k_creator_filter = None;
                                s.client.ext.t3k_page = 1;
                                let q = s.tones_t3k_search.text.clone();
                                let sort = s.tones_t3k_sort.clone();
                                let cat = s.tones_t3k_category.clone();
                                s.proto
                                    .fetch_tone3000_with_creator(&mut s.client, "search", &q, &sort, &cat, "");
                            })
                            .child(icon_el(&s.assets, "ui-close", 10.0, theme.accent())),
                    ),
            )
        } else {
            el()
        }
    } else {
        el()
    };

    let mut content = col().w_full().gap(10.0);
    let fav_auth_ok = signed_in && !s.client.ext.t3k_auth_expired;

    if favorites_mode && !fav_auth_ok {
        let auth_msg = if s.client.ext.t3k_auth_expired {
            tr("tone3000.tone3000SessionExpiredSignIn")
        } else {
            tr("common.signInWithTone3000To")
        };
        content = content.child(
            col()
                .w_full()
                .py(44.0)
                .items_center()
                .gap(12.0)
                .child(icon_el(&s.assets, "ui-heart", 26.0, theme.text_muted()))
                .child(
                    text(auth_msg)
                        .font(theme.ui_font(13.0, 500.0))
                        .color(theme.text_secondary()),
                )
                .child(skinned_button(
                    "t3k/fav-signin",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-external"),
                    Some(tr("common.signInWithTone3000")),
                    None,
                    32.0,
                    11.5,
                    false,
                    |s| {
                        s.proto.start_tone3000_oauth();
                        s.client.set_toast(tr("tone3000.completeSignInInYour"));
                    },
                )),
        );
    } else if s.client.ext.t3k_loading {
        content = content.child(
            el().w_full().py(40.0).center().child(
                text(tr("tone3000.loadingTone3000Captures"))
                    .font(theme.ui_font(12.5, 500.0))
                    .color(theme.text_muted()),
            ),
        );
    } else if !s.client.ext.t3k_error.is_empty() {
        content = content.child(
            col()
                .w_full()
                .padding(16.0)
                .gap(8.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.warning())
                .child(
                    text(tr_args(
                        "tone3000.tone3000Notice",
                        &[("error", &s.client.ext.t3k_error)],
                    ))
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.warning()),
                )
                .child(
                    text(tr("tone3000.signInWithTone3000In"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_muted()),
                )
                .children((!signed_in).then(|| {
                    skinned_button(
                        "t3k/err-signin",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-external"),
                        Some(tr("common.signInWithTone3000")),
                        None,
                        30.0,
                        11.0,
                        false,
                        |s| {
                            s.proto.start_tone3000_oauth();
                            s.client.set_toast(tr("tone3000.completeSignInInYour"));
                        },
                    )
                })),
        );
    } else if s.client.ext.t3k_tones.is_empty() {
        content = content.child(
            col()
                .w_full()
                .py(40.0)
                .items_center()
                .gap(10.0)
                .child(
                    text(if favorites_mode {
                        tr("tone3000.noFavouritedTonesFoundOn")
                    } else {
                        tr("tone3000.noCapturesMatchedThisSearch")
                    })
                    .font(theme.ui_font(12.5, 500.0))
                    .color(theme.text_secondary()),
                )
                .child(if !favorites_mode {
                    skinned_button(
                        "t3k/load",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(tr("tone3000.loadPopularCaptures")),
                        None,
                        30.0,
                        11.5,
                        false,
                        |s| {
                            s.tones_t3k_search = crate::text_field::TextEdit::new("");
                            s.tones_t3k_category = "all".to_string();
                            s.tones_t3k_sort = "downloads-all-time".to_string();
                            s.t3k_creator_filter = None;
                            s.client.ext.t3k_page = 1;
                            s.proto.fetch_tone3000_with_creator(
                                &mut s.client,
                                "search",
                                "",
                                "downloads-all-time",
                                "all",
                                "",
                            );
                        },
                    )
                } else {
                    el()
                }),
        );
    } else {
        let avail_w = s.viewport[0] - if show_sidebar && !above { 200.0 } else { 40.0 };
        let cols = (avail_w / 245.0).floor().clamp(1.0, 5.0) as usize;

        let mut tones_sorted: Vec<&Tone3000Tone> = s.client.ext.t3k_tones.iter().collect();

        if !favorites_mode && s.tones_t3k_sort == "name-az" {
            tones_sorted.sort_by(|a, b| compare_names(&a.title, &b.title));
        }

        let owned_index = T3kOwnedIndex::from_state(s);
        let mut cards: Vec<El> = Vec::with_capacity(tones_sorted.len());

        for tone in tones_sorted {
            cards.push(build_result_card(s, theme, tone, &owned_index, false, "s", false));
        }

        let mut iter = cards.into_iter();

        loop {
            let mut r = row().w_full().gap(10.0);
            let mut n = 0;

            for _ in 0..cols {
                if let Some(c) = iter.next() {
                    r = r.child(c);
                    n += 1;
                }
            }

            if n == 0 {
                break;
            }

            for _ in n..cols {
                r = r.child(el().grow(1.0).min_w(0.0));
            }

            content = content.child(r);
        }

        if s.client.ext.t3k_total_pages > 1 {
            let cur_p = s.client.ext.t3k_page.max(1);
            let tot_p = s.client.ext.t3k_total_pages.max(1);
            content = content.child(
                row()
                    .w_full()
                    .pt(6.0)
                    .justify_center()
                    .center_y()
                    .gap(10.0)
                    .child(skinned_button(
                        "t3k/prev-p",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-prev"),
                        Some(tr("common.prev")),
                        None,
                        26.0,
                        10.5,
                        cur_p <= 1,
                        move |s| {
                            s.client.ext.t3k_page = (s.client.ext.t3k_page - 1).max(1);

                            if favorites_mode {
                                s.proto
                                    .fetch_tone3000_with_creator(&mut s.client, "favorites", "", "", "", "");
                            } else {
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
                        },
                    ))
                    .child(
                        text(tr_args("common.page3", &[("page", &cur_p), ("total", &tot_p)]))
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.text_secondary()),
                    )
                    .child(skinned_button(
                        "t3k/next-p",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-next"),
                        Some(tr("common.next")),
                        None,
                        26.0,
                        10.5,
                        cur_p >= tot_p,
                        move |s| {
                            s.client.ext.t3k_page += 1;

                            if favorites_mode {
                                s.proto
                                    .fetch_tone3000_with_creator(&mut s.client, "favorites", "", "", "", "");
                            } else {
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
                        },
                    )),
            );
        }
    }

    let page = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(10.0)
        .child(creator_chip)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(content),
        );

    if show_sidebar {
        with_menu(theme, above, menu, page)
    } else {
        row().w_full().grow(1.0).min_h(0.0).child(page)
    }
}

fn build_result_card(
    s: &AppState,
    theme: &Theme,
    tone: &Tone3000Tone,
    owned_index: &T3kOwnedIndex,
    push_detail: bool,
    key_prefix: &str,
    compact_tile: bool,
) -> El {
    let tone_clone = tone.clone();
    let tone_det = tone.clone();
    let tone_imp = tone.clone();
    let is_ir = is_ir_tone(tone);
    let lib_status = owned_index.import_status(tone);
    let owned = lib_status != "none";
    let signed_in = !s
        .client
        .ext
        .setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
        .is_empty();
    let favorited = s.client.ext.t3k_favorites_ids.contains(&tone.id);
    let fav_tid = tone.id.clone();
    let thumb_h = if compact_tile { 96.0 } else { 112.0 };

    let art = if let Some(px) = s.assets.remote_image(&tone.thumbnail_url, 320.0) {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(thumb_h)
            .pixels_fit(&px, SurfaceFit::Fill)
    } else {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(thumb_h)
            .center()
            .fill(set_alpha(theme.text(), 0.05))
            .child(
                text(tone_initials(&tone.title))
                    .font(theme.title_font(24.0))
                    .color(set_alpha(theme.text(), 0.22)),
            )
    };

    let badges = row()
        .w_full()
        .padding(7.0)
        .gap(4.0)
        .items_start()
        .child(if owned {
            el().px(6.0).py(2.0).radius(4.0).fill(argb(0xCC164A28)).child(
                text(if lib_status == "imported" {
                    format!("✓ {}", tr("common.inLibrary"))
                } else {
                    tr("common.partlyImported").to_string()
                })
                .font(theme.ui_font(8.5, 700.0))
                .color(argb(0xFFFFFFFF)),
            )
        } else {
            el()
        })
        .child(spacer())
        .child(if is_ir {
            el().px(6.0).py(2.0).radius(4.0).fill(argb(0xCC0D2A42)).child(
                text(tr("common.ir"))
                    .font(theme.ui_font(8.5, 700.0))
                    .color(theme.info_col()),
            )
        } else if !tone.architecture.is_empty() {
            el().px(6.0)
                .py(2.0)
                .radius(4.0)
                .fill(argb(0xCC141519))
                .border(1.0, set_alpha(theme.accent(), 0.6))
                .child(
                    text(tone.architecture.as_str())
                        .font(theme.ui_font(8.5, 700.0))
                        .color(theme.accent()),
                )
        } else {
            el()
        });

    let cover = el()
        .w_full()
        .h(thumb_h)
        .clip_rounded(0.0)
        .child(art)
        .child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h(thumb_h)
                .gradient(argb(0x22000000), argb(0x880B0C10)),
        )
        .child(col().w_full().child(badges));

    let card_root = if compact_tile {
        col().w(212.0)
    } else {
        col().grow(1.0).min_w(0.0)
    };

    let mut card = card_root
        .key(format!("t3k/card/{key_prefix}/{}", tone.id))
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| open_tone_detail(s, tone_clone.clone(), push_detail))
        .child(cover)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .padding(10.0)
                .gap(4.0)
                .child(
                    text(tone.title.as_str())
                        .font(theme.title_font(12.5))
                        .color(theme.text())
                        .truncate(),
                )
                .child(
                    text(tr_args(
                        "common.by3",
                        &[
                            ("shared", &creator_label(tone)),
                            ("value", &describe_t3k_gear(&tone.gear)),
                        ],
                    ))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.text_muted())
                    .truncate(),
                )
                .child(
                    row()
                        .w_full()
                        .pt(2.0)
                        .center_y()
                        .gap(8.0)
                        .child(
                            text(describe_t3k_contents(tone))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(spacer())
                        .child(
                            text(format!("↓ {}", format_compact_count(tone.downloads)))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(if tone.favorites > 0 {
                            text(format!("♥ {}", format_compact_count(tone.favorites)))
                                .font(theme.ui_font(10.0, 500.0))
                                .color(theme.text_muted())
                        } else {
                            el()
                        }),
                ),
        );

    if !compact_tile {
        let mut foot_row = row()
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(6.0)
            .center_y()
            .fill(set_alpha(theme.text(), 0.025));

        if signed_in {
            let pending = s.client.ext.t3k_favorites_pending.contains(&tone.id);
            foot_row = foot_row.child(
                el().key(format!("t3k/cfav/{key_prefix}/{}", tone.id))
                    .size(26.0, 26.0)
                    .radius(5.0)
                    .center()
                    .hover_fill(set_alpha(theme.text(), 0.08))
                    .cursor(if pending { Cursor::Default } else { Cursor::Pointer })
                    .help(if favorited {
                        tr("common.removeFromFavourites")
                    } else {
                        tr("common.addToFavourites")
                    })
                    .on_press(move |s: &mut AppState| {
                        if !s.client.ext.t3k_favorites_pending.contains(&fav_tid) {
                            s.proto.toggle_tone3000_favorite(&mut s.client, &fav_tid);
                        }
                    })
                    .child(icon_el(
                        &s.assets,
                        if favorited { "ui-heart-filled" } else { "ui-heart" },
                        13.0,
                        if favorited {
                            theme.preset_favorite()
                        } else {
                            theme.text_secondary()
                        },
                    )),
            );
        }

        foot_row = foot_row
            .child(spacer())
            .child(skinned_button(
                &format!("t3k/cdet/{key_prefix}/{}", tone.id),
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(tr("common.details")),
                None,
                25.0,
                10.0,
                false,
                move |s| open_tone_detail(s, tone_det.clone(), push_detail),
            ))
            .child(skinned_button(
                &format!("t3k/cimp/{key_prefix}/{}", tone.id),
                theme,
                &s.assets,
                if owned { ButtonLook::Edged } else { ButtonLook::Primary },
                Some("ui-download"),
                Some(if owned {
                    tr("common.reImport")
                } else {
                    tr("common.import2")
                }),
                None,
                25.0,
                10.0,
                false,
                move |s| {
                    if tone_imp.models.is_empty() {
                        open_tone_detail(s, tone_imp.clone(), push_detail);
                    } else {
                        let rt = if is_ir_tone(&tone_imp) { "ir" } else { "nam" };
                        let mut queued = 0usize;

                        for m in &tone_imp.models {
                            if !m.download_url.is_empty() {
                                s.proto.send(
                                    "importRemoteResource",
                                    crate::model_ext::tone3000_import_request(
                                        &tone_imp,
                                        m,
                                        rt,
                                        &format!("t3k-imp-{}", m.id),
                                    ),
                                );
                                queued += 1;
                            }
                        }

                        s.client.set_toast(tr_args(
                            "tone3000.importingCapturesFrom",
                            &[("count", &queued), ("title", &tone_imp.title)],
                        ));
                    }
                },
            ));

        card = card.child(el().w_full().h(1.0).fill(theme.border())).child(foot_row);
    }

    card
}

// ── Mode 2: By Audio / Tone2Vec Similarity ─────────────────────────────────────

fn build_audio_search_view(s: &AppState, theme: &Theme) -> El {
    let gear_opts = [
        ("all", tr("tone3000.allNamGear")),
        ("amp", tr("common.amps")),
        ("amp-cab", tr("tone3000.fullRigsAmpCab")),
        ("pedal", tr("common.pedalsFx")),
        ("outboard", tr("tone3000.preampsOutboard")),
    ];
    let cur_g = s.client.ext.t3k_audio_gear.as_str();
    let cur_g_label = gear_opts
        .iter()
        .find(|(v, _)| *v == cur_g)
        .map(|(_, l)| *l)
        .unwrap_or(tr("tone3000.allNamGear"));
    let gear_dd = dropdown(
        "t3k/audio-gear",
        s,
        theme,
        cur_g_label,
        Some(170.0),
        28.0,
        gear_opts
            .iter()
            .map(|(v, l)| DropdownItem::new(*l, *v == cur_g))
            .collect(),
        move |s, i| {
            let val = gear_opts.get(i).map(|(v, _)| *v).unwrap_or("all");
            s.client.ext.t3k_audio_gear = val.to_string();

            if let Some((t, m)) = s.client.ext.t3k_audio_seed_model.clone() {
                s.proto.fetch_tone3000_similar_model(&mut s.client, &t, &m);
            }
        },
    );

    let verified_on = s.client.ext.t3k_audio_verified_only;
    let has_seed = s.client.ext.t3k_audio_seed_model.is_some();

    let header_card = col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            if let Some((seed_tone, seed_model)) = &s.client.ext.t3k_audio_seed_model {
                row()
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .gap(8.0)
                    .center_y()
                    .radius(7.0)
                    .fill(theme.accent_tint())
                    .border(1.0, set_alpha(theme.accent(), 0.5))
                    .child(icon_el(&s.assets, "ui-waveform", 14.0, theme.accent()))
                    .child(
                        text(tr_args(
                            "tone3000.matchingA2CapturesSimilarTo",
                            &[("title", &seed_tone.title), ("name", &seed_model.name)],
                        ))
                        .font(theme.ui_font(11.5, 600.0))
                        .color(theme.text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(skinned_button(
                        "t3k/audio-clear-seed",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        Some(tr("common.clear")),
                        None,
                        24.0,
                        10.0,
                        false,
                        |s| {
                            s.client.ext.t3k_audio_req_seq = s.client.ext.t3k_audio_req_seq.wrapping_add(1);
                            s.client.ext.t3k_audio_loading = false;
                            s.client.ext.t3k_audio_pending_wav.clear();
                            s.client.ext.t3k_audio_seed_model = None;
                            s.client.ext.t3k_audio_results.clear();
                            s.client.ext.t3k_audio_status.clear();
                            s.client.ext.t3k_audio_error.clear();
                        },
                    ))
            } else {
                col()
                    .w_full()
                    .padding(14.0)
                    .gap(6.0)
                    .items_center()
                    .radius(8.0)
                    .fill(set_alpha(theme.text(), 0.03))
                    .border(1.0, theme.border_medium())
                    .child(icon_el(&s.assets, "ui-waveform", 22.0, theme.accent()))
                    .child(
                        text(tr("tone3000.tone2vecSimilaritySearchA2Nam"))
                            .font(theme.title_font(13.5))
                            .color(theme.text()),
                    )
                    .child(
                        text(tr("tone3000.openAnyA2NamCapture"))
                            .font(theme.ui_font(11.0, 400.0))
                            .color(theme.text_secondary())
                            .w_full()
                            .wrap(),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .pt(4.0)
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
                                        text_input(&s.t3k_audio_file_path, theme.ui_font(11.0, 400.0))
                                            .single_line()
                                            .label(tr("tone3000.audioFilePath"))
                                            .placeholder(tr("tone3000.pathToAudioFileWav"), theme.text_muted())
                                            .color(theme.text())
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .on_edit(|s: &mut AppState| &mut s.t3k_audio_file_path)
                                            .on_submit(|s: &mut AppState, _tx| {
                                                let p = s.t3k_audio_file_path.text.trim().to_string();

                                                if !p.is_empty() && std::path::Path::new(&p).exists() {
                                                    let name = std::path::Path::new(&p)
                                                        .file_name()
                                                        .map(|n| n.to_string_lossy().into_owned())
                                                        .unwrap_or_else(|| p.clone());
                                                    s.client.ext.t3k_audio_source_label = format!(
                                                        "{name} ({:.1}s–{:.1}s)",
                                                        s.t3k_audio_start_sec, s.t3k_audio_end_sec
                                                    );
                                                    s.proto.fetch_tone3000_similar_audio_clip(
                                                        &mut s.client,
                                                        &p,
                                                        s.t3k_audio_start_sec,
                                                        s.t3k_audio_end_sec,
                                                    );
                                                } else {
                                                    s.client.set_toast(tr("tone3000.audioFileNotFoundEnter"));
                                                }
                                            }),
                                    ),
                            )
                            .child(skinned_button(
                                "t3k/aud-browse",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                Some("ui-folder"),
                                Some(tr("common.browse")),
                                None,
                                28.0,
                                10.5,
                                false,
                                |s| {
                                    s.proto
                                        .send("browseTone3000AudioFile", json!({ "requestId": "t3k-audio" }));
                                },
                            ))
                            .child(
                                text(tr_args(
                                    "tone3000.snippetSS",
                                    &[
                                        ("start", &format!("{:.1}", s.t3k_audio_start_sec)),
                                        ("end", &format!("{:.1}", s.t3k_audio_end_sec)),
                                    ],
                                ))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                            )
                            .child(skinned_button(
                                "t3k/aud-s-",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                None,
                                Some(tr("tone3000.start")),
                                None,
                                24.0,
                                9.5,
                                s.t3k_audio_start_sec <= 0.0,
                                |s| {
                                    s.t3k_audio_start_sec = (s.t3k_audio_start_sec - 1.0).max(0.0);
                                },
                            ))
                            .child(skinned_button(
                                "t3k/aud-s+",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                None,
                                Some(tr("tone3000.start2")),
                                None,
                                24.0,
                                9.5,
                                false,
                                |s| {
                                    s.t3k_audio_start_sec =
                                        (s.t3k_audio_start_sec + 1.0).min((s.t3k_audio_end_sec - 1.0).max(0.0));
                                },
                            ))
                            .child(skinned_button(
                                "t3k/aud-e-",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                None,
                                Some(tr("tone3000.end")),
                                None,
                                24.0,
                                9.5,
                                s.t3k_audio_end_sec <= s.t3k_audio_start_sec + 1.0,
                                |s| {
                                    s.t3k_audio_end_sec = (s.t3k_audio_end_sec - 1.0).max(s.t3k_audio_start_sec + 1.0);
                                },
                            ))
                            .child(skinned_button(
                                "t3k/aud-e+",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                None,
                                Some(tr("tone3000.end2")),
                                None,
                                24.0,
                                9.5,
                                false,
                                |s| {
                                    s.t3k_audio_end_sec = (s.t3k_audio_end_sec + 1.0).min(120.0);
                                },
                            )),
                    )
            },
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    text(tr("common.gear"))
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.text_secondary()),
                )
                .child(gear_dd)
                .child(skinned_button(
                    "t3k/audio-verified",
                    theme,
                    &s.assets,
                    if verified_on {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some(if verified_on { "ui-check" } else { "ui-verified" }),
                    Some(tr("tone3000.verifiedCreatorsOnly")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.client.ext.t3k_audio_verified_only = !s.client.ext.t3k_audio_verified_only;

                        if let Some((t, m)) = s.client.ext.t3k_audio_seed_model.clone() {
                            s.proto.fetch_tone3000_similar_model(&mut s.client, &t, &m);
                        } else {
                            let p = s.t3k_audio_file_path.text.trim().to_string();

                            if !p.is_empty() && std::path::Path::new(&p).exists() {
                                s.proto.fetch_tone3000_similar_audio_clip(
                                    &mut s.client,
                                    &p,
                                    s.t3k_audio_start_sec,
                                    s.t3k_audio_end_sec,
                                );
                            }
                        }
                    },
                ))
                .child(spacer())
                .child(skinned_button(
                    "t3k/audio-run",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-search"),
                    Some(tr("tone3000.findMatchingTones")),
                    None,
                    28.0,
                    11.0,
                    (!has_seed && s.t3k_audio_file_path.text.trim().is_empty()) || s.client.ext.t3k_audio_loading,
                    |s| {
                        if let Some((t, m)) = s.client.ext.t3k_audio_seed_model.clone() {
                            s.proto.fetch_tone3000_similar_model(&mut s.client, &t, &m);
                        } else {
                            let p = s.t3k_audio_file_path.text.trim().to_string();

                            if !p.is_empty() && std::path::Path::new(&p).exists() {
                                s.proto.fetch_tone3000_similar_audio_clip(
                                    &mut s.client,
                                    &p,
                                    s.t3k_audio_start_sec,
                                    s.t3k_audio_end_sec,
                                );
                            } else {
                                s.client.set_toast(tr("tone3000.audioFileNotFoundEnter"));
                            }
                        }
                    },
                )),
        )
        .child(if !s.client.ext.t3k_audio_error.is_empty() {
            text(s.client.ext.t3k_audio_error.as_str())
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.warning())
        } else if !s.client.ext.t3k_audio_status.is_empty() {
            text(s.client.ext.t3k_audio_status.as_str())
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.text_secondary())
        } else {
            el()
        });

    let mut results_col = col().w_full().gap(8.0);

    if s.client.ext.t3k_audio_loading {
        results_col = results_col.child(
            el().w_full().py(32.0).center().child(
                text(tr("tone3000.searchingTone2vecIndex"))
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.text_muted()),
            ),
        );
    } else {
        for (idx, item) in s.client.ext.t3k_audio_results.iter().enumerate() {
            let pct = (item.score * 100.0).clamp(0.0, 100.0).round() as i32;
            let tone_open = item.tone.clone();
            let tone_imp = item.tone.clone();
            let model_imp = crate::model_ext::Tone3000Model {
                id: item.model_id.clone(),
                name: item.model_name.clone(),
                download_url: item.download_url.clone(),
                size_label: item.size_label.clone(),
                architecture: item.architecture.clone(),
            };
            let murl = item.download_url.clone();
            let mname = item.model_name.clone();
            let mid = item.model_id.clone();
            let creator = item.tone.creator.clone();
            let gear = item.tone.gear.clone();
            let keep_as_sim = crate::model_ext::tone3000_preview_keep_as(&item.tone, &model_imp, "nam");
            let thumb = if let Some(px) = s.assets.remote_image(&item.tone.thumbnail_url, 128.0) {
                el().size(48.0, 48.0)
                    .radius(7.0)
                    .clip_rounded(7.0)
                    .child(el().size(48.0, 48.0).pixels_fit(&px, SurfaceFit::Fill))
            } else {
                el().size(48.0, 48.0)
                    .radius(7.0)
                    .center()
                    .fill(set_alpha(theme.text(), 0.07))
                    .child(
                        text(tone_initials(&item.tone.title))
                            .font(theme.ui_font(12.0, 700.0))
                            .color(theme.text_muted()),
                    )
            };
            results_col = results_col.child(
                row()
                    .key(format!("t3k/sim/{idx}/{}", item.model_id))
                    .w_full()
                    .padding(10.0)
                    .gap(10.0)
                    .center_y()
                    .radius(9.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| open_tone_detail(s, tone_open.clone(), false))
                    .child(thumb)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(item.tone.title.as_str())
                                    .font(theme.title_font(13.0))
                                    .color(theme.text())
                                    .truncate(),
                            )
                            .child(
                                text(tr_args(
                                    "tone3000.by2",
                                    &[
                                        ("modelName", &item.model_name),
                                        ("tone", &creator_label(&item.tone)),
                                        ("gear", &describe_t3k_gear(&item.tone.gear)),
                                    ],
                                ))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.text_muted())
                                .truncate(),
                            ),
                    )
                    .child(
                        el().px(8.0)
                            .py(3.0)
                            .radius(12.0)
                            .fill(theme.accent_tint())
                            .border(1.0, set_alpha(theme.accent(), 0.5))
                            .child(
                                text(tr_args("tone3000.match2", &[("pct", &pct)]))
                                    .font(theme.ui_font(10.0, 700.0))
                                    .color(theme.accent()),
                            ),
                    )
                    .child(skinned_button(
                        &format!("t3k/sim-prev/{}", item.model_id),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-play"),
                        Some(tr("common.preview")),
                        None,
                        26.0,
                        10.5,
                        murl.is_empty(),
                        move |s| {
                            let nid = compat_node_id(s, "nam");

                            if nid.is_empty() {
                                s.client
                                    .set_toast(tr_args("tone3000.addAnAmpNamTo", &[("mname", &mname)]));
                                return;
                            }

                            s.client.ext.t3k_preview_active = true;
                            s.client.ext.t3k_preview_loading = true;
                            s.client.ext.t3k_preview_node_id = nid.clone();
                            s.client.ext.t3k_preview_name = mname.clone();
                            s.proto.send(
                                "previewRemoteResource",
                                json!({
                                    "resourceType": "nam",
                                    "tempResourceId": format!("preview:tone3000:{mid}"),
                                    "nodeId": nid,
                                    "resourceIndex": 0,
                                    "url": murl,
                                    "name": mname,
                                    "source": "tone3000",
                                    "sourceId": mid,
                                    "creator": creator,
                                    "gear": gear,
                                    "keepAs": keep_as_sim,
                                }),
                            );
                            s.client
                                .set_toast(tr_args("tone3000.downloadingPreviewing", &[("mname", &mname)]));
                        },
                    ))
                    .child(skinned_button(
                        &format!("t3k/sim-imp/{}", item.model_id),
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-download"),
                        Some(tr("common.import2")),
                        None,
                        26.0,
                        10.5,
                        item.download_url.is_empty(),
                        move |s| {
                            s.proto.send(
                                "importRemoteResource",
                                crate::model_ext::tone3000_import_request(
                                    &tone_imp,
                                    &model_imp,
                                    "nam",
                                    &format!("t3k-imp-{}", model_imp.id),
                                ),
                            );
                            s.client
                                .set_toast(tr_args("tone3000.importing", &[("name", &model_imp.name)]));
                        },
                    )),
            );
        }
    }

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(16.0)
        .gap(12.0)
        .child(header_card)
        .child(results_col)
}

// ── Tone Detail Page (`core/ui/ts/tone3000TonePage.ts`) ────────────────────────

fn build_tone_detail_page(s: &AppState, theme: &Theme, tone: &Tone3000Tone) -> El {
    let is_ir = is_ir_tone(tone);
    let rtype = if is_ir { "ir" } else { "nam" };
    let owned_index = T3kOwnedIndex::from_state(s);
    let owned_ids = &owned_index.provider_keys;
    let lib_status = owned_index.import_status(tone);
    let signed_in = !s
        .client
        .ext
        .setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
        .is_empty();
    let favorited = s.client.ext.t3k_favorites_ids.contains(&tone.id);
    let hot_rank = s
        .client
        .ext
        .t3k_discover_tones
        .iter()
        .position(|t| t.id == tone.id)
        .map(|i| i + 1);

    let back_label = if let Some(prev) = s.client.ext.t3k_tone_stack.last() {
        tr_args("common.backTo", &[("cleanCurrent", &prev.title)])
    } else {
        match s.tones_t3k_mode {
            crate::app_state::T3kMode::Discover => tr("tone3000.backToDiscover").to_string(),
            crate::app_state::T3kMode::Audio => tr("tone3000.backToByAudio").to_string(),
            crate::app_state::T3kMode::Favorites => tr("tone3000.backToFavourites").to_string(),
            crate::app_state::T3kMode::Search => tr("tone3000.backToResults").to_string(),
        }
    };

    let sel_count = tone
        .models
        .iter()
        .filter(|m| s.tones_t3k_selected_models.contains(&m.id) && !m.download_url.is_empty())
        .count();
    let importable_count = tone.models.iter().filter(|m| !m.download_url.is_empty()).count();
    let effective_sel = if sel_count > 0 { sel_count } else { importable_count };

    // Hero Banner with cover art + dark scrim
    let banner_h = 200.0;
    let banner_bg = if let Some(px) = s.assets.remote_image(&tone.thumbnail_url, 720.0) {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(banner_h)
            .pixels_fit(&px, SurfaceFit::Fill)
    } else {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(banner_h)
            .fill(set_alpha(theme.accent(), 0.14))
    };
    let banner_scrim = el()
        .absolute(0.0, 0.0)
        .w_full()
        .h(banner_h)
        .gradient(argb(0x780B0C10), argb(0xF20B0C10));

    let mut facts = row().gap(6.0).center_y().flex_wrap();

    if let Some(rank) = hot_rank {
        facts = facts.child(
            el().px(8.0)
                .py(2.0)
                .radius(10.0)
                .fill(set_alpha(theme.accent(), 0.28))
                .border(1.0, theme.accent())
                .child(
                    text(tr_args("tone3000.onTheHotList", &[("rank", &rank)]))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(argb(0xFFFFFFFF)),
                ),
        );
    }

    facts = facts.child(
        el().px(8.0)
            .py(2.0)
            .radius(10.0)
            .fill(argb(0x880B0C10))
            .border(1.0, argb(0x33FFFFFF))
            .child(
                text(format!(
                    "{} · {}",
                    describe_t3k_contents(tone),
                    describe_t3k_gear(&tone.gear)
                ))
                .font(theme.ui_font(9.5, 600.0))
                .color(argb(0xE8FFFFFF)),
            ),
    );

    if !tone.published_at.is_empty() {
        let date_short = tone.published_at.split('T').next().unwrap_or(&tone.published_at);
        facts = facts.child(
            el().px(8.0).py(2.0).radius(10.0).fill(argb(0x880B0C10)).child(
                text(tr_args("common.published", &[("published", &date_short)]))
                    .font(theme.ui_font(9.5, 500.0))
                    .color(argb(0xCCFFFFFF)),
            ),
        );
    }

    if lib_status != "none" {
        facts = facts.child(
            el().px(8.0)
                .py(2.0)
                .radius(10.0)
                .fill(set_alpha(theme.success(), 0.25))
                .border(1.0, set_alpha(theme.success(), 0.6))
                .child(
                    text(if lib_status == "imported" {
                        format!("✓ {}", tr("library.inYourLibrary"))
                    } else {
                        tr("tone3000.partlyInYourLibrary").to_string()
                    })
                    .font(theme.ui_font(9.5, 700.0))
                    .color(argb(0xFFFFFFFF)),
                ),
        );
    }

    let cr_user = tone.creator.clone();
    let cr_label = creator_label(tone);
    let tone_imp_all = tone.clone();
    let tone_blend = tone.clone();
    let tone_url = tone.url.clone();
    let fav_tid = tone.id.clone();

    let import_btn_lbl = if tone.models.is_empty() {
        tr("common.import2").to_string()
    } else if is_ir {
        tr_args("tone3000.importIrs", &[("count", &effective_sel)])
    } else {
        tr_args("tone3000.importModels", &[("count", &effective_sel)])
    };

    let banner_actions = fit_row(s, "t3k/det-actions", || {
        let mut banner_actions = row().gap(8.0).center_y().child(skinned_button(
            "t3k/det-imp",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-download"),
            Some(&import_btn_lbl),
            None,
            30.0,
            11.0,
            effective_sel == 0,
            move |s| {
                let mut imported = 0usize;
                let any_checked = tone_imp_all
                    .models
                    .iter()
                    .any(|m| s.tones_t3k_selected_models.contains(&m.id));

                for m in &tone_imp_all.models {
                    if (!any_checked || s.tones_t3k_selected_models.contains(&m.id)) && !m.download_url.is_empty() {
                        s.proto.send(
                            "importRemoteResource",
                            crate::model_ext::tone3000_import_request(
                                &tone_imp_all,
                                m,
                                rtype,
                                &format!("t3k-imp-{}", m.id),
                            ),
                        );
                        imported += 1;
                    }
                }

                s.client
                    .set_toast(tr_args("tone3000.queuedTone3000Imports", &[("count", &imported)]));
            },
        ));

        if !is_ir && tone.models.len() > 1 {
            banner_actions = banner_actions.child(skinned_button(
                "t3k/det-blend",
                theme,
                &s.assets,
                ButtonLook::Edged,
                narrow_icon("ui-sliders"),
                Some(tr("tone3000.importCreateBlend")),
                None,
                30.0,
                11.0,
                effective_sel == 0,
                move |s| {
                    let mut expected_reqs = std::collections::HashSet::new();
                    let any_checked = tone_blend
                        .models
                        .iter()
                        .any(|m| s.tones_t3k_selected_models.contains(&m.id));

                    for m in &tone_blend.models {
                        if (!any_checked || s.tones_t3k_selected_models.contains(&m.id)) && !m.download_url.is_empty() {
                            let req_id = format!("t3k-blend-{}", m.id);
                            expected_reqs.insert(req_id.clone());
                            s.proto.send(
                                "importRemoteResource",
                                crate::model_ext::tone3000_import_request(&tone_blend, m, "nam", &req_id),
                            );
                        }
                    }

                    let imported = expected_reqs.len();

                    if imported > 0 {
                        s.client.ext.pending_blend_import = Some(crate::model_ext::PendingBlendImport {
                            title: tone_blend.title.clone(),
                            category: if tone_blend.gear.is_empty() {
                                "amp".to_string()
                            } else {
                                tone_blend.gear.clone()
                            },
                            expected_req_ids: expected_reqs,
                            imported_model_ids: Vec::new(),
                            ready: false,
                        });
                        s.client.set_toast(tr_args(
                            "tone3000.importingModelsBlendEditorWill",
                            &[("imported", &imported)],
                        ));
                    }
                },
            ));
        }

        if signed_in {
            banner_actions = banner_actions.child(skinned_button(
                "t3k/det-fav",
                theme,
                &s.assets,
                if favorited {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                Some(if favorited { "ui-heart-filled" } else { "ui-heart" }),
                Some(if favorited {
                    tr("common.favourited")
                } else {
                    tr("common.favourite")
                }),
                None,
                30.0,
                11.0,
                s.client.ext.t3k_favorites_pending.contains(&tone.id),
                move |s| s.proto.toggle_tone3000_favorite(&mut s.client, &fav_tid),
            ));
        }

        banner_actions = banner_actions.child(skinned_button(
            "t3k/det-web",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-external"),
            Some("Tone3000"),
            None,
            30.0,
            11.0,
            false,
            move |s| s.proto.open_url(&tone_url),
        ));
        banner_actions
    });

    let show_cover_tile = s.viewport[0] >= 640.0;
    let cover_tile = if show_cover_tile {
        let art = if let Some(px) = s.assets.remote_image(&tone.thumbnail_url, 360.0) {
            el().size(164.0, 164.0).pixels_fit(&px, SurfaceFit::Fill)
        } else {
            el().size(164.0, 164.0)
                .center()
                .fill(set_alpha(theme.accent(), 0.22))
                .child(
                    text(tone_initials(&tone.title))
                        .font(theme.title_font(42.0))
                        .color(argb(0xAAFFFFFF)),
                )
        };
        el().size(164.0, 164.0)
            .radius(10.0)
            .clip_rounded(10.0)
            .border(1.0, argb(0x44FFFFFF))
            .child(art)
    } else {
        el()
    };

    let hero_banner = el()
        .w_full()
        .h(banner_h)
        .radius(12.0)
        .clip_rounded(12.0)
        .border(1.0, theme.border())
        .child(banner_bg)
        .child(banner_scrim)
        .child(
            row()
                .w_full()
                .h(banner_h)
                .padding(18.0)
                .gap(18.0)
                .center_y()
                .child(cover_tile)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .gap(8.0)
                        .child(facts)
                        .child(spacer())
                        .child(
                            text(tone.title.as_str())
                                .font(theme.title_font(20.0))
                                .color(argb(0xFFFFFFFF))
                                .truncate(),
                        )
                        .child(
                            row()
                                .gap(10.0)
                                .center_y()
                                .child(creator_avatar(s, theme, &tone.creator_avatar_url, &cr_label, 22.0))
                                .child(
                                    row()
                                        .key("t3k/det-creator")
                                        .gap(4.0)
                                        .center_y()
                                        .px(6.0)
                                        .py(2.0)
                                        .radius(5.0)
                                        .hover_fill(argb(0x28FFFFFF))
                                        .cursor(Cursor::Pointer)
                                        .on_press(move |s: &mut AppState| {
                                            browse_creator(s, cr_user.clone(), cr_label.clone())
                                        })
                                        .child(
                                            text(creator_label(tone))
                                                .font(theme.ui_font(12.0, 600.0))
                                                .color(argb(0xFFFFFFFF)),
                                        )
                                        .child(if tone.creator_verified {
                                            icon_el(&s.assets, "ui-verified", 12.0, theme.accent())
                                        } else {
                                            el()
                                        }),
                                )
                                .child(
                                    text(tr_args(
                                        "tone3000.downloadsFavourites",
                                        &[
                                            ("downloads", &format_thousands(tone.downloads)),
                                            ("favorites", &format_thousands(tone.favorites)),
                                        ],
                                    ))
                                    .font(theme.ui_font(11.0, 500.0))
                                    .color(argb(0xCCFFFFFF)),
                                ),
                        )
                        .child(banner_actions),
                ),
        );

    let stack_detail = s.viewport[0] < 840.0;

    // Left column: About this tone + Captured gear + Tags + License
    let desc_raw = tone.description.trim();
    let long_desc = desc_raw.len() > 280;
    let desc_shown = if long_desc && !s.t3k_desc_expanded {
        let mut end = 280;

        while !desc_raw.is_char_boundary(end) && end > 0 {
            end -= 1;
        }

        format!("{}…", &desc_raw[..end])
    } else {
        desc_raw.to_string()
    };

    let mut about_card = col()
        .w(if stack_detail { f32::INFINITY } else { 310.0 })
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            text(tr("tone3000.aboutThisTone"))
                .font(theme.title_font(13.5))
                .color(theme.text()),
        );

    if desc_raw.is_empty() {
        about_card = about_card.child(
            text(tr("tone3000.theCreatorHasNotWritten"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        );
    } else {
        about_card = about_card.child(
            text(desc_shown)
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.text_secondary())
                .w_full()
                .wrap(),
        );

        if long_desc {
            about_card = about_card.child(
                el().key("t3k/desc-more")
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut AppState| s.t3k_desc_expanded = !s.t3k_desc_expanded)
                    .child(
                        text(if s.t3k_desc_expanded {
                            tr("common.showLess")
                        } else {
                            tr("common.showMore")
                        })
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.accent()),
                    ),
            );
        }
    }

    if !tone.makes.is_empty() {
        about_card = about_card.child(
            text(tr_upper("common.capturedGear"))
                .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                .color(theme.text_muted()),
        );
        let mut chips = row().w_full().gap(5.0).flex_wrap();

        for mk in &tone.makes {
            let q = mk.clone();
            let g = tone.gear.clone();
            chips = chips.child(
                el().key(format!("t3k/mk/{mk}"))
                    .px(8.0)
                    .py(3.0)
                    .radius(12.0)
                    .fill(set_alpha(theme.text(), 0.07))
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| search_for(s, q.clone(), g.clone()))
                    .child(text(mk.as_str()).font(theme.ui_font(10.0, 500.0)).color(theme.text())),
            );
        }

        about_card = about_card.child(chips);
    }

    if !tone.tags.is_empty() {
        about_card = about_card.child(
            text(tr_upper("common.tags"))
                .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                .color(theme.text_muted()),
        );
        let mut chips = row().w_full().gap(5.0).flex_wrap();

        for tg in &tone.tags {
            let q = tg.clone();
            let g = tone.gear.clone();
            chips = chips.child(
                el().key(format!("t3k/tg/{tg}"))
                    .px(8.0)
                    .py(3.0)
                    .radius(12.0)
                    .fill(set_alpha(theme.text(), 0.06))
                    .hover_fill(theme.accent_tint())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| search_for(s, q.clone(), g.clone()))
                    .child(
                        text(format!("#{tg}"))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.text_secondary()),
                    ),
            );
        }

        about_card = about_card.child(chips);
    }

    if !tone.license.is_empty() {
        about_card = about_card.child(
            text(tr_args(
                "tone3000.license",
                &[("license", &tone.license.to_uppercase())],
            ))
            .font(theme.ui_font(10.0, 500.0))
            .color(theme.text_muted()),
        );
    }

    // Right column: Models / IRs list with All / None, checkboxes, owned check, Find similar, Preview, Import
    let all_ids: Vec<String> = tone
        .models
        .iter()
        .filter(|m| !m.download_url.is_empty())
        .map(|m| m.id.clone())
        .collect();
    let models_head = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            text(if is_ir { tr("common.irs") } else { tr("common.models") })
                .font(theme.title_font(13.5))
                .color(theme.text()),
        )
        .child(if !tone.models.is_empty() {
            text(tr_args(
                "common.ofSelected",
                &[("count", &sel_count), ("total", &tone.models.len())],
            ))
            .font(theme.ui_font(10.5, 500.0))
            .color(theme.text_muted())
        } else {
            el()
        })
        .child(spacer())
        .child(if tone.models.len() > 1 {
            row()
                .gap(6.0)
                .child(skinned_button(
                    "t3k/sel-all",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("common.all")),
                    None,
                    22.0,
                    10.0,
                    false,
                    move |s| {
                        for id in &all_ids {
                            s.tones_t3k_selected_models.insert(id.clone());
                        }
                    },
                ))
                .child(skinned_button(
                    "t3k/sel-none",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("common.none")),
                    None,
                    22.0,
                    10.0,
                    false,
                    |s| {
                        s.tones_t3k_selected_models.clear();
                    },
                ))
        } else {
            el()
        });

    let mut models_list = col().w_full().gap(6.0);

    if tone.models.is_empty() {
        models_list = models_list.child(
            text(if s.client.ext.t3k_models_loading_for == tone.id {
                tr("tone3000.loadingModelsFromTone3000")
            } else {
                tr("tone3000.thisToneHasNoDownloadable")
            })
            .font(theme.ui_font(11.5, 500.0))
            .color(theme.text_muted()),
        );
    } else {
        for m in &tone.models {
            let mname = m.name.clone();
            let mid = m.id.clone();
            let mid_chk = m.id.clone();
            let murl = m.download_url.clone();
            let creator = tone.creator.clone();
            let gear = tone.gear.clone();
            let mname2 = mname.clone();
            let murl2 = murl.clone();
            let mid2 = mid.clone();
            let tone_one = tone.clone();
            let model_one = m.clone();
            let tone_sim = tone.clone();
            let model_sim = m.clone();
            let keep_as_det = crate::model_ext::tone3000_preview_keep_as(tone, m, rtype);
            let checked = s.tones_t3k_selected_models.contains(&m.id);
            let is_owned = owned_ids.contains(&m.id);
            let arch_txt = if !m.architecture.is_empty() {
                m.architecture.clone()
            } else {
                tone.architecture.clone()
            };
            let is_a2 = arch_txt.eq_ignore_ascii_case("A2") || arch_txt == "2";
            let facts_txt = [
                arch_txt.clone(),
                if m.size_label.is_empty() || m.size_label.eq_ignore_ascii_case("custom") {
                    String::new()
                } else {
                    m.size_label.clone()
                },
            ]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");

            models_list = models_list.child(
                row()
                    .key(format!("t3k/m/{}", m.id))
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .gap(8.0)
                    .center_y()
                    .radius(8.0)
                    .fill(if checked {
                        theme.accent_tint()
                    } else {
                        set_alpha(theme.text(), 0.03)
                    })
                    .border(
                        1.0,
                        if checked {
                            set_alpha(theme.accent(), 0.7)
                        } else {
                            theme.border()
                        },
                    )
                    .child(skinned_button(
                        &format!("t3k/chk/{}", m.id),
                        theme,
                        &s.assets,
                        if checked { ButtonLook::Active } else { ButtonLook::Edged },
                        if checked { Some("ui-check") } else { None },
                        None,
                        Some(20.0),
                        20.0,
                        10.0,
                        murl.is_empty(),
                        move |s| {
                            if s.tones_t3k_selected_models.contains(&mid_chk) {
                                s.tones_t3k_selected_models.remove(&mid_chk);
                            } else {
                                s.tones_t3k_selected_models.insert(mid_chk.clone());
                            }
                        },
                    ))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(
                                row()
                                    .gap(6.0)
                                    .center_y()
                                    .child(
                                        text(m.name.as_str())
                                            .font(theme.ui_font(12.0, 600.0))
                                            .color(theme.text())
                                            .truncate(),
                                    )
                                    .child(if is_owned {
                                        text("✓")
                                            .font(theme.ui_font(11.0, 700.0))
                                            .color(theme.success())
                                            .help(tr("tone3000.alreadyInYourLibrary"))
                                    } else {
                                        el()
                                    }),
                            )
                            .child(if !facts_txt.is_empty() {
                                text(facts_txt)
                                    .font(theme.ui_font(9.5, 500.0))
                                    .color(theme.text_muted())
                            } else {
                                el()
                            }),
                    )
                    .child(if !is_ir && is_a2 {
                        skinned_button(
                            &format!("t3k/sim-m/{}", m.id),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-waveform"),
                            Some(tr("common.findSimilar")),
                            None,
                            24.0,
                            9.5,
                            false,
                            move |s| {
                                s.client.ext.t3k_selected_tone = None;
                                s.client.ext.t3k_tone_stack.clear();
                                s.tones_t3k_mode = crate::app_state::T3kMode::Audio;
                                s.proto
                                    .fetch_tone3000_similar_model(&mut s.client, &tone_sim, &model_sim);
                            },
                        )
                    } else {
                        el()
                    })
                    .child(skinned_button(
                        &format!("t3k/prev/{}", m.id),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-play"),
                        Some(tr("common.preview")),
                        None,
                        24.0,
                        10.0,
                        murl.is_empty(),
                        move |s| {
                            let nid = compat_node_id(s, rtype);

                            if nid.is_empty() {
                                let slot = if rtype.eq_ignore_ascii_case("ir") {
                                    tr("tone3000.aCabIr")
                                } else {
                                    tr("tone3000.anAmpNam")
                                };
                                s.client.set_toast(tr_args(
                                    "tone3000.addToTheChainTo",
                                    &[("slot", &slot), ("mname", &mname)],
                                ));
                                return;
                            }

                            s.client.ext.t3k_preview_active = true;
                            s.client.ext.t3k_preview_loading = true;
                            s.client.ext.t3k_preview_node_id = nid.clone();
                            s.client.ext.t3k_preview_name = mname.clone();
                            s.proto.send(
                                "previewRemoteResource",
                                json!({
                                    "resourceType": rtype,
                                    "tempResourceId": format!("preview:tone3000:{mid}"),
                                    "nodeId": nid,
                                    "resourceIndex": 0,
                                    "url": murl,
                                    "name": mname,
                                    "source": "tone3000",
                                    "sourceId": mid,
                                    "creator": creator,
                                    "gear": gear,
                                    "keepAs": keep_as_det,
                                }),
                            );
                            s.client
                                .set_toast(tr_args("tone3000.downloadingPreviewing", &[("mname", &mname)]));
                        },
                    ))
                    .child(skinned_button(
                        &format!("t3k/imp/{}", m.id),
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-download"),
                        Some(tr("common.import2")),
                        None,
                        24.0,
                        10.0,
                        murl2.is_empty(),
                        move |s| {
                            s.proto.send(
                                "importRemoteResource",
                                crate::model_ext::tone3000_import_request(
                                    &tone_one,
                                    &model_one,
                                    rtype,
                                    &format!("t3k-imp-{mid2}"),
                                ),
                            );
                            s.client
                                .set_toast(tr_args("tone3000.downloadingImporting", &[("mname2", &mname2)]));
                        },
                    )),
            );
        }
    }

    let models_card = col()
        .w(if stack_detail { f32::INFINITY } else { 0.0 })
        .grow(if stack_detail { 0.0 } else { 1.0 })
        .min_w(0.0)
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(models_head)
        .child(models_list);

    // Bottom related strips: "More from <creator>" and "Similar tones" (scrollable up to 12 items)
    let mut related_rows = col().w_full().gap(16.0);

    if !s.client.ext.t3k_creator_more_tones.is_empty() {
        let cr_u = tone.creator.clone();
        let cr_l = creator_label(tone);
        let mut strip = row().w_full().gap(10.0).scroll_x();

        for t in s.client.ext.t3k_creator_more_tones.iter().take(12) {
            strip = strip.child(build_result_card(s, theme, t, &owned_index, true, "more", true));
        }

        related_rows = related_rows.child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(creator_avatar(s, theme, &tone.creator_avatar_url, &cr_l, 22.0))
                        .child(
                            text(tr_args("common.moreFrom", &[("label", &cr_l)]))
                                .font(theme.title_font(14.5))
                                .color(theme.text()),
                        )
                        .child(spacer())
                        .child(
                            el().key("t3k/more-cr-all")
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| browse_creator(s, cr_u.clone(), cr_l.clone()))
                                .child(
                                    text(tr("common.seeAll"))
                                        .font(theme.ui_font(11.0, 600.0))
                                        .color(theme.accent()),
                                ),
                        ),
                )
                .child(strip),
        );
    }

    if !s.client.ext.t3k_similar_tones.is_empty() {
        let sim_q = s.client.ext.t3k_similar_query.clone();
        let sim_g = tone.gear.clone();
        let sim_lbl = s.client.ext.t3k_similar_label.clone();
        let mut strip = row().w_full().gap(10.0).scroll_x();

        for t in s.client.ext.t3k_similar_tones.iter().take(12) {
            strip = strip.child(build_result_card(s, theme, t, &owned_index, true, "sim", true));
        }

        related_rows = related_rows.child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text(tr("common.similarTones"))
                                .font(theme.title_font(14.5))
                                .color(theme.text()),
                        )
                        .child(if !sim_lbl.is_empty() {
                            text(sim_lbl).font(theme.ui_font(11.0, 500.0)).color(theme.text_muted())
                        } else {
                            el()
                        })
                        .child(spacer())
                        .child(
                            el().key("t3k/sim-all")
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| search_for(s, sim_q.clone(), sim_g.clone()))
                                .child(
                                    text(tr("common.seeAll"))
                                        .font(theme.ui_font(11.0, 600.0))
                                        .color(theme.accent()),
                                ),
                        ),
                )
                .child(strip),
        );
    }

    let detail_columns = if stack_detail {
        col().w_full().gap(14.0).child(models_card).child(about_card)
    } else {
        row()
            .w_full()
            .gap(14.0)
            .items_start()
            .child(about_card)
            .child(models_card)
    };

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(16.0)
        .gap(14.0)
        .child(row().w_full().center_y().gap(8.0).child(skinned_button(
            "t3k/back",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-prev"),
            Some(&back_label),
            None,
            28.0,
            11.0,
            false,
            |s| {
                s.tones_t3k_selected_models.clear();
                s.t3k_desc_expanded = false;

                if let Some(prev) = s.client.ext.t3k_tone_stack.pop() {
                    let tid = prev.id.clone();

                    for m in &prev.models {
                        if !m.download_url.is_empty() {
                            s.tones_t3k_selected_models.insert(m.id.clone());
                        }
                    }

                    s.client.ext.t3k_selected_tone = Some(prev.clone());
                    s.proto.fetch_tone3000_tone_rows(&mut s.client, &prev);

                    if prev.models.is_empty() {
                        s.client.ext.t3k_models_loading_for = tid.clone();
                        s.client.ext.t3k_models_pending.insert(tid.clone(), 2);
                        s.proto.fetch_tone3000_models(&tid);
                    }
                } else {
                    s.client.ext.t3k_selected_tone = None;
                }
            },
        )))
        .child(hero_banner)
        .child(detail_columns)
        .child(related_rows)
}
