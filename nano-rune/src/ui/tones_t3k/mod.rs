pub(crate) mod audio_search;
mod cards;
mod detail;
mod detail_body;
mod detail_related;
mod discover;
mod footer;
mod hero;
pub(crate) mod import;
mod phone;
mod search;

use detail::*;
use discover::*;
use footer::{fetch_list, search_from_first};
pub(crate) use footer::{page_text, updated_text};
pub(crate) use phone::filter_panel;
use search::*;

use crate::app_config;
use crate::app_state::{AppState, DropdownItem, T3kMode};
use crate::i18n::{tr, tr_args};
use crate::model_ext::{Tone3000Creator, Tone3000Tone};
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::widgets::{ButtonLook, dropdown, icon_el, skinned_button};
use rune::{Color, Cursor, El, SurfaceFit, col, el, row, spacer, text, text_input};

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

pub(crate) fn format_thousands(n: i64) -> String {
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

/// What a gear is called: "Full Rig", "Cab IR" (`describeTone3000Gear`).
pub fn describe_t3k_gear(gear: &str) -> String {
    let key = gear.trim().to_lowercase();

    let known = match key.as_str() {
        "amp" => "common.amp",
        "amp-cab" | "full-rig" => "common.fullRig",
        "pedal" => "common.pedal",
        "outboard" | "preamp" => "tone3000.preamp",
        "cab" | "cab-ir" => "common.cabIr",
        "space" | "room-ir" => "tone3000.roomIr",
        "ir" => "common.ir",
        "experimental" => "tone3000.experimental",
        "" => "common.tone",
        _ => {
            let mut letters = key.chars();
            let first = letters.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
            return first + letters.as_str();
        }
    };

    tr(known).to_string()
}

/// "3 IRs", "1 model · A2": what the tone holds.
fn describe_t3k_contents(tone: &Tone3000Tone) -> String {
    if is_ir_tone(tone) {
        let count = if tone.irs_count > 0 {
            tone.irs_count
        } else {
            tone.models_count.max(tone.models.len())
        };
        return tr_args("tone3000.irs", &[("count", &count)]);
    }

    let count = tr_args(
        "library.modelCount",
        &[("count", &tone.models_count.max(tone.models.len()))],
    );

    match tone.architecture.as_str() {
        a if a.contains('2') => format!("{count} · A2"),
        a if a.contains('1') => format!("{count} · A1"),
        _ => count,
    }
}

/// Whether the account is signed in and TONE3000 still takes its sign-in.
pub(crate) fn favourites_open(s: &AppState) -> bool {
    signed_in(s) && !s.client.ext.t3k_auth_expired
}

pub(crate) fn signed_in(s: &AppState) -> bool {
    !s.client
        .ext
        .setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
        .is_empty()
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
pub(crate) struct T3kOwnedIndex {
    pub pack_counts: std::collections::HashMap<String, usize>,
    pub provider_keys: std::collections::HashSet<String>,
}

impl T3kOwnedIndex {
    pub fn from_state(s: &AppState) -> Self {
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

/// Ticks the models of a tone that are not in the library.
pub(crate) fn tick_missing(s: &mut AppState, tone: &Tone3000Tone) {
    let owned = T3kOwnedIndex::from_state(s).provider_keys;
    s.tones_t3k_selected_models = import::first_ticked(&tone.models, |id| owned.contains(id));
}

/// Shows the tab's list again: fetched within the hour it asks for nothing, and it puts back what
/// the picker's TONE3000 tab may have shown since.
pub(crate) fn show_tab(s: &mut AppState) {
    match s.tones_t3k_mode {
        T3kMode::Discover => s.proto.fetch_tone3000_discover(&mut s.client, false),
        T3kMode::Audio => {}
        T3kMode::Search | T3kMode::Favorites => fetch_list(s),
    }
}

/// Opens a tone's page on the TONE3000 tab.
pub(crate) fn open_tone(s: &mut AppState, tone: Tone3000Tone) {
    open_tone_detail(s, tone, false);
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
    tick_missing(s, &tone);

    s.t3k_desc_expanded = false;
    s.client.ext.t3k_selected_tone = Some(tone.clone());
    s.client.ext.t3k_models_loading_for = tid.clone();
    s.client.ext.t3k_models_pending.insert(tid.clone(), 1);
    s.proto.fetch_tone3000_models(&s.client, &tid);
    s.client.ext.t3k_related = Default::default();
}

fn browse_creator(s: &mut AppState, username: String, label: String) {
    s.t3k_creator_filter = Some((username, label));
    s.tones_t3k_search = crate::text_field::TextEdit::new("");
    search_from_first(s);
}

fn search_for(s: &mut AppState, query: String, gear: String) {
    s.t3k_creator_filter = None;
    s.tones_t3k_search = crate::text_field::TextEdit::new(&query);

    if let Some(category) = category_of_gear(&gear) {
        s.tones_t3k_category = category.to_string();
    }

    search_from_first(s);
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

/// The parts of the tab that are offered while `shown` is up, with their names.
fn modes(shown: T3kMode) -> Vec<(T3kMode, &'static str)> {
    [
        (T3kMode::Discover, tr("tone3000.discover")),
        (T3kMode::Search, tr("common.search")),
        (T3kMode::Audio, tr("common.byAudio")),
        (T3kMode::Favorites, tr("common.favourites")),
    ]
    .into_iter()
    .filter(|(mode, _)| *mode != T3kMode::Audio || audio_search::offered(shown == T3kMode::Audio))
    .collect()
}

fn show_mode(s: &mut AppState, mode: T3kMode) {
    s.client.ext.t3k_selected_tone = None;
    s.client.ext.t3k_tone_stack.clear();
    s.tones_t3k_mode = mode;

    match mode {
        T3kMode::Discover => s.proto.fetch_tone3000_discover(&mut s.client, false),
        T3kMode::Search => fetch_list(s),
        T3kMode::Audio => {}
        T3kMode::Favorites => {
            s.client.ext.t3k_page = 1;
            s.client.ext.t3k_fav_refresh_attempted = false;
            fetch_list(s);
        }
    }
}

/// The orders a search can come in, with their names.
fn sorts() -> [(&'static str, &'static str); 4] {
    [
        ("downloads-all-time", tr("common.mostPopular")),
        ("newest", tr("common.mostRecent")),
        ("downloads-weekly", tr("common.trending")),
        ("name-az", tr("common.nameAZ2")),
    ]
}

/// The one chosen, by its place in [`sorts`].
fn sort_index(s: &AppState) -> usize {
    sorts().iter().position(|(v, _)| *v == s.tones_t3k_sort).unwrap_or(0)
}

fn sort_by(s: &mut AppState, index: usize) {
    s.tones_t3k_sort = sorts().get(index).map_or("downloads-all-time", |(v, _)| v).to_string();
    search_from_first(s);
}

/// The search over TONE3000.
fn search_field(s: &AppState, theme: &Theme, height: f32) -> El {
    row()
        .w(0.0)
        .grow(1.0)
        .min_w(if s.is_phone() { 90.0 } else { 130.0 })
        .h(height)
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
                .help(tr("tone3000.searchTone3000"))
                .placeholder(tr("tone3000.searchTones"), theme.text_muted())
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.tones_t3k_search)
                .on_submit(|s: &mut AppState, _tx| search_from_first(s)),
        )
}

/// What is under the controls: a tone's page, or the list of the mode that is on.
fn build_mode(s: &AppState, theme: &Theme) -> El {
    if let Some(tone) = &s.client.ext.t3k_selected_tone {
        return build_tone_detail_page(s, theme, tone);
    }

    match s.tones_t3k_mode {
        T3kMode::Discover => build_discover_view(s, theme),
        T3kMode::Audio => audio_search::build_audio_search_view(s, theme),
        T3kMode::Search => build_search_view(s, theme, false),
        T3kMode::Favorites => build_search_view(s, theme, true),
    }
}

pub fn build_tone3000_tab(s: &AppState, theme: &Theme) -> El {
    if s.is_phone() {
        return phone::build(s, theme);
    }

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
            .on_press(move |s: &mut AppState| show_mode(s, mode))
            .child(
                text(lbl)
                    .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                    .color(if active { theme.accent() } else { theme.text() }),
            )
    };

    let sort_dd = dropdown(
        "t3k/sort-dd",
        s,
        theme,
        sorts()[sort_index(s)].1,
        Some(132.0),
        30.0,
        sorts()
            .iter()
            .enumerate()
            .map(|(i, (_, l))| DropdownItem::new(*l, i == sort_index(s)))
            .collect(),
        sort_by,
    )
    .help(tr("common.sort"));

    let show_search_controls = in_detail || matches!(s.tones_t3k_mode, T3kMode::Discover | T3kMode::Search);
    let search_controls = if show_search_controls {
        row()
            .grow(1.0)
            .min_w(240.0)
            .gap(6.0)
            .center_y()
            .child(search_field(s, theme, 30.0))
            .child(sort_dd)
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
                search_from_first,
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
            row().gap(5.0).center_y().children(
                modes(s.tones_t3k_mode)
                    .into_iter()
                    .map(|(mode, name)| mode_btn(mode, name)),
            ),
        )
        .child(search_controls)
        .children(creator_chip(s, theme).filter(|_| !in_detail));

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(brand_row)
        .child(controls_bar)
        .child(el().w_full().h(1.0).fill(theme.border()))
        .child(build_mode(s, theme))
        .children((!in_detail && s.tones_t3k_mode != T3kMode::Audio).then(|| el().w_full().h(1.0).fill(theme.border())))
        .children((!in_detail && s.tones_t3k_mode != T3kMode::Audio).then(|| footer::build_footer(s, theme)))
}

/// "Tones by <creator> ×" while Search is limited to one creator.
fn creator_chip(s: &AppState, theme: &Theme) -> Option<El> {
    if s.tones_t3k_mode != T3kMode::Search {
        return None;
    }

    let (_, label) = s.t3k_creator_filter.as_ref()?;
    Some(
        row()
            .key("t3k/creator-chip")
            .h(28.0)
            .pl(11.0)
            .pr(5.0)
            .gap(5.0)
            .center_y()
            .radius(14.0)
            .fill(theme.accent_tint())
            .border(1.0, set_alpha(theme.accent(), 0.5))
            .child(
                text(tr("tone3000.tonesBy"))
                    .font(theme.ui_font(11.0, 400.0))
                    .color(theme.text_secondary()),
            )
            .child(
                text(label.as_str())
                    .font(theme.ui_font(11.0, 700.0))
                    .color(theme.text()),
            )
            .child(
                el().key("t3k/clear-creator")
                    .role("button")
                    .focusable(true)
                    .size(18.0, 18.0)
                    .radius(9.0)
                    .center()
                    .hover_fill(set_alpha(theme.accent(), 0.2))
                    .cursor(Cursor::Pointer)
                    .help(tr("tone3000.showEveryCreatorsTones"))
                    .on_press(|s: &mut AppState| {
                        s.t3k_creator_filter = None;
                        search_from_first(s);
                    })
                    .child(icon_el(&s.assets, "ui-close", 9.0, theme.accent())),
            ),
    )
}
