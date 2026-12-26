//! The tones on the dialog's TONE3000 tab and the models of the one that is open
//! (`tone3000ToneList.ts`, `tone3000Rows.ts`, `tone3000BulkImport.ts`).

use rune::{Color, Cursor, El, col, el, row, spacer, text};

use super::picker_t3k::{is_ir, note};
use super::picker_t3k_act::{blend_all, hear, import_missing, is_heard, press_model, select};
use crate::app_state::{AppState, RpT3kDetailTab, RpT3kMode};
use crate::i18n::{tr, tr_args};
use crate::model::ResourcePickerState;
use crate::model_ext::{Tone3000Model, Tone3000Tone};
use crate::theme::{Theme, set_alpha};
use crate::ui::resource_picker::stop_remote_preview;
use crate::ui::resource_rows::build_resource_thumbnail;
use crate::ui::tones_t3k::audio_search::matched_model;
use crate::ui::tones_t3k::{T3kOwnedIndex, format_thousands, signed_in};
use crate::ui::widgets::{ButtonLook, icon_el, segmented, skinned_button};

fn badge(theme: &Theme, label: String, color: Color) -> El {
    el().px(6.0)
        .py(1.0)
        .radius(8.0)
        .fill(set_alpha(color, 0.16))
        .child(text(label).font(theme.ui_font(11.0, 600.0)).color(color))
}

fn small_button(
    s: &AppState,
    theme: &Theme,
    key: String,
    look: ButtonLook,
    label: &str,
    help: &str,
    act: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        &key,
        theme,
        &s.assets,
        look,
        None,
        Some(label),
        None,
        24.0,
        10.0,
        false,
        act,
    )
    .help(help.to_string())
}

/// Who made the tone, how many models it has and how popular it is. A search is already narrowed
/// to one kind of gear, so the gear only shows for favourites and audio matches.
fn meta_text(tone: &Tone3000Tone, with_gear: bool) -> String {
    let count = tone.models_count.max(tone.models.len());
    let parts = [
        if with_gear { tone.gear.clone() } else { String::new() },
        if tone.creator.is_empty() {
            String::new()
        } else {
            tr_args("common.by", &[("author", &tone.creator)])
        },
        tr_args("library.modelCount", &[("count", &count)]),
        tr_args("common.downloads", &[("count", &format_thousands(tone.downloads))]),
        tone.platform.clone(),
    ];
    parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// "Imported", "2/5 imported", or "3 imported" while the models are not known.
fn imported_text(tone: &Tone3000Tone, owned: &T3kOwnedIndex) -> Option<String> {
    if tone.models.is_empty() {
        return owned
            .pack_counts
            .get(&format!("tone:{}", tone.id))
            .map(|count| tr_args("tone3000.imported2", &[("count", count)]));
    }

    let all = tone.models.len();
    let here = tone
        .models
        .iter()
        .filter(|m| owned.provider_keys.contains(&m.id))
        .count();

    match here {
        0 => None,
        _ if here == all => Some(tr("common.imported2").to_string()),
        _ => Some(tr_args("tone3000.imported", &[("imported", &here), ("count", &all)])),
    }
}

fn architecture_text(version: &str) -> String {
    match version.trim() {
        "" => String::new(),
        v if v.eq_ignore_ascii_case("custom") => tr("common.custom").to_string(),
        v if v.starts_with(['A', 'a']) => v.to_uppercase(),
        v => format!("A{v}"),
    }
}

fn model_row(
    s: &AppState,
    theme: &Theme,
    rp: &ResourcePickerState,
    tone: &Tone3000Tone,
    model: &Tone3000Model,
    owned: bool,
) -> El {
    let id = &model.id;
    let heard = is_heard(s, model);
    let loading = heard && s.client.ext.t3k_preview_loading;
    let marked = heard || s.lib_ui.cab_remote.as_ref().is_some_and(|(_, m)| m.id == *id);
    let architecture = architecture_text(&model.architecture);
    let held = std::rc::Rc::new((rp.clone(), tone.clone(), model.clone()));
    let similar = (!is_ir(rp) && architecture == "A2").then(|| {
        let held = held.clone();
        small_button(
            s,
            theme,
            format!("rp-t3k/sim/{id}"),
            ButtonLook::Edged,
            tr("tone3000.similar"),
            tr("tone3000.findSimilarA2CapturesUsing"),
            move |s| {
                s.rp_t3k_mode = RpT3kMode::ByAudio;
                s.rp_t3k_expanded_tone_id = None;
                s.proto.fetch_tone3000_similar_model(&mut s.client, &held.1, &held.2);
            },
        )
    });
    let listen = (!s.resource_picker_for_cab_match).then(|| {
        let held = held.clone();

        let help = match (heard, loading) {
            (_, true) => tr("tone3000.loadingPreview"),
            (true, _) => tr("common.stopPreview"),
            _ => tr("tone3000.previewInTheEffect"),
        };

        super::chrome::icon_button(
            s,
            &format!("rp-t3k/prev/{id}"),
            match (heard, loading) {
                (_, true) => "ui-refresh",
                (true, _) => "ui-stop",
                _ => "ui-play",
            },
            11.0,
            theme.modal_text(),
            set_alpha(theme.modal_text(), 0.1),
            help,
            move |s| {
                if !is_heard(s, &held.2) {
                    hear(s, &held.0, &held.1, &held.2);
                } else if !s.client.ext.t3k_preview_loading {
                    stop_remote_preview(s);
                }
            },
        )
    });
    let take = {
        let held = held.clone();
        small_button(
            s,
            theme,
            format!("rp-t3k/load/{id}"),
            ButtonLook::Edged,
            tr("common.select2"),
            tr("tone3000.importItAndUseIt"),
            move |s| select(s, &held.1, &held.2),
        )
    };
    // Only some rows have Similar and In library, so they come before the architecture: what
    // follows it is the same width in every row, and the A1 and A2 badges line up.
    let rest_opacity = if marked { 1.0 } else { 0.0 };
    let similar = similar.map(|button| row().center_y().group_opacity(rest_opacity, 1.0).child(button));
    let actions = row()
        .gap(4.0)
        .center_y()
        .group_opacity(rest_opacity, 1.0)
        .children(listen)
        .child(take);
    let taken = held.clone();
    row()
        .key(format!("rp-t3k/m/{id}"))
        .role("option")
        .focusable(true)
        .hover_group()
        .w_full()
        .px(10.0)
        .py(3.0)
        .min_h(32.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(if marked {
            theme.accent_tint()
        } else {
            Color::TRANSPARENT
        })
        .border(1.0, if marked { theme.accent() } else { Color::TRANSPARENT })
        .hover_fill(if marked {
            theme.accent_tint()
        } else {
            set_alpha(theme.modal_text(), 0.05)
        })
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| press_model(s, &held.0, &held.1, &held.2))
        .on_double_press(move |s: &mut AppState| select(s, &taken.1, &taken.2))
        .child(
            text(if model.name.is_empty() { id } else { &model.name }.as_str())
                .font(theme.ui_font(11.5, 500.0))
                .color(theme.modal_text())
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .truncate(),
        )
        .children(similar)
        .children(owned.then(|| {
            badge(theme, tr("common.inLibrary").to_string(), theme.success()).help(tr("tone3000.alreadyInYourLibrary"))
        }))
        .children((!architecture.is_empty()).then(|| badge(theme, architecture.clone(), theme.accent())))
        .child(actions)
}

/// How many of the models are imported, with Import All and Create Blend for the rest.
fn models_bar(s: &AppState, theme: &Theme, rp: &ResourcePickerState, tone: &Tone3000Tone, owned: &T3kOwnedIndex) -> El {
    let count = tone.models.len();
    let here = tone
        .models
        .iter()
        .filter(|m| owned.provider_keys.contains(&m.id))
        .count();
    let rest = count - here;
    let status = if rest == 0 {
        tr_args("tone3000.allModelsImported", &[("count", &count)])
    } else {
        tr_args("tone3000.ofModelsImported", &[("imported", &here), ("count", &count)])
    };
    let import = (rest > 0).then(|| {
        let held = (rp.clone(), tone.clone());
        small_button(
            s,
            theme,
            format!("rp-t3k/imp-all/{}", tone.id),
            ButtonLook::Edged,
            if here > 0 {
                tr("common.importRemaining")
            } else {
                tr("common.importAll")
            },
            &tr_args("tone3000.importTheModelsNotIn", &[("count", &rest)]),
            move |s| import_missing(s, &held.0, &held.1),
        )
    });
    let blend = (!is_ir(rp)).then(|| {
        let held = (rp.clone(), tone.clone());
        let first = if rest > 0 {
            tr("tone3000.importEveryModelThenOpen")
        } else {
            tr("common.open")
        };
        small_button(
            s,
            theme,
            format!("rp-t3k/blend/{}", tone.id),
            ButtonLook::Edged,
            tr("common.createBlend"),
            &tr_args("tone3000.aBlendOfThemIn", &[("remaining", &first)]),
            move |s| blend_all(s, &held.0, &held.1),
        )
    });
    row()
        .w_full()
        .px(10.0)
        .gap(6.0)
        .center_y()
        .child(
            text(status)
                .key("rp-t3k/imported")
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted())
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .truncate(),
        )
        .children(import)
        .children(blend)
}

fn models(s: &AppState, theme: &Theme, rp: &ResourcePickerState, tone: &Tone3000Tone, owned: &T3kOwnedIndex) -> El {
    if tone.models.is_empty() {
        let ext = &s.client.ext;
        let coming = ext.t3k_models_loading_for == tone.id || ext.t3k_models_pending.contains_key(&tone.id);
        return note(
            theme,
            if coming {
                tr("common.loadingModels")
            } else {
                tr("tone3000.noModelsAvailable")
            },
        );
    }

    let rows: Vec<El> = tone
        .models
        .iter()
        .map(|m| model_row(s, theme, rp, tone, m, owned.provider_keys.contains(&m.id)))
        .collect();
    col()
        .w_full()
        .px(6.0)
        .pb(8.0)
        .gap(2.0)
        .children((tone.models.len() > 1).then(|| models_bar(s, theme, rp, tone, owned)))
        .children(rows)
}

fn details(theme: &Theme, tone: &Tone3000Tone) -> El {
    let or_unknown = |value: &str| match value.trim() {
        "" => tr("common.unknown").to_string(),
        value => value.to_string(),
    };
    let facts = [
        (tr("common.gear"), or_unknown(&tone.gear)),
        (tr("library.platform"), or_unknown(&tone.platform)),
        (
            tr("common.models"),
            tone.models_count.max(tone.models.len()).to_string(),
        ),
        (tr("common.downloads2"), format_thousands(tone.downloads)),
        (tr("common.author"), or_unknown(&tone.creator)),
    ];
    let pill = |children: Vec<El>| {
        row()
            .px(8.0)
            .py(3.0)
            .gap(5.0)
            .center_y()
            .radius(10.0)
            .fill(set_alpha(theme.modal_text(), 0.07))
            .children(children)
    };
    let small = |label: String, weight: f32, color: Color| text(label).font(theme.ui_font(10.5, weight)).color(color);

    let description = match tone.description.trim() {
        "" => tr("common.noDescriptionProvided"),
        description => description,
    };

    let tags: Vec<El> = if tone.tags.is_empty() {
        vec![small(tr("common.noTags").to_string(), 400.0, theme.modal_text_muted())]
    } else {
        tone.tags
            .iter()
            .map(|tag| pill(vec![small(tag.clone(), 400.0, theme.modal_text_secondary())]))
            .collect()
    };
    col()
        .w_full()
        .px(12.0)
        .pb(10.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .flex_wrap()
                .children(facts.into_iter().map(|(label, value)| {
                    pill(vec![
                        small(label.to_string(), 400.0, theme.modal_text_muted()),
                        small(value, 600.0, theme.modal_text()),
                    ])
                })),
        )
        .child(
            text(description)
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_secondary())
                .w_full()
                .wrap(),
        )
        .child(row().w_full().gap(5.0).flex_wrap().children(tags))
}

fn toggle(s: &mut AppState, id: &str, fetch: bool) {
    if s.rp_t3k_expanded_tone_id.as_deref() == Some(id) {
        s.rp_t3k_expanded_tone_id = None;
        return;
    }

    s.rp_t3k_expanded_tone_id = Some(id.to_string());
    s.rp_t3k_detail_tab = RpT3kDetailTab::Models;

    if fetch && !s.client.ext.t3k_models_pending.contains_key(id) {
        s.client.ext.t3k_models_loading_for = id.to_string();
        s.client.ext.t3k_models_pending.insert(id.to_string(), 1);
        s.proto.fetch_tone3000_models(&s.client, id);
    }
}

fn tone_box(
    s: &AppState,
    theme: &Theme,
    rp: &ResourcePickerState,
    tone: &Tone3000Tone,
    owned: &T3kOwnedIndex,
    matched: Option<(f64, Tone3000Model)>,
) -> El {
    let id = &tone.id;
    let open = s.rp_t3k_expanded_tone_id.as_deref() == Some(id.as_str());

    let title = match tone.title.trim() {
        "" => tr("common.untitledTone"),
        title => title,
    };

    let score = matched.as_ref().map(|(score, _)| {
        badge(
            theme,
            tr_args(
                "tone3000.match2",
                &[("pct", &((score * 100.0).clamp(0.0, 100.0).round() as i32))],
            ),
            theme.accent(),
        )
    });
    let favourite = signed_in(s).then(|| {
        let on = s.client.ext.t3k_favorites_ids.contains(id);
        let toggled = id.clone();
        super::chrome::icon_button(
            s,
            &format!("rp-t3k/fav/{id}"),
            if on { "ui-heart-filled" } else { "ui-heart" },
            13.0,
            if on {
                theme.preset_favorite()
            } else {
                theme.modal_text_muted()
            },
            set_alpha(theme.modal_text(), 0.08),
            if on {
                tr("tone3000.removeFromTone3000Favourites")
            } else {
                tr("tone3000.addToTone3000Favourites")
            },
            move |s| {
                if !s.client.ext.t3k_favorites_pending.contains(&toggled) {
                    s.proto.toggle_tone3000_favorite(&mut s.client, &toggled);
                }
            },
        )
    });
    let hint = if open {
        tr("common.hideModels")
    } else if matched.is_some() {
        tr("tone3000.showAllModelsInPack")
    } else {
        tr("common.showModels")
    };
    let (pressed, fetch) = (id.clone(), tone.models.is_empty());
    let head = row()
        .key(format!("rp-t3k/hdr/{id}"))
        .role("button")
        .focusable(true)
        .w_full()
        .px(10.0)
        .py(7.0)
        .gap(10.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .hover_fill(set_alpha(theme.modal_text(), 0.05))
        .on_press(move |s: &mut AppState| toggle(s, &pressed, fetch))
        .child(build_resource_thumbnail(
            s,
            theme,
            &rp.resource_type,
            &tone.thumbnail_url,
        ))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(title)
                                .font(theme.ui_font(12.5, 500.0))
                                .color(theme.modal_text())
                                .min_w(0.0)
                                .truncate(),
                        )
                        .children(score),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(meta_text(tone, s.rp_t3k_mode != RpT3kMode::Browse))
                                .font(theme.ui_font(10.5, 400.0))
                                .color(theme.modal_text_muted())
                                .min_w(0.0)
                                .truncate(),
                        )
                        .children(imported_text(tone, owned).map(|label| badge(theme, label, theme.success()))),
                ),
        )
        .children(favourite)
        .child(
            icon_el(
                &s.assets,
                if open { "ui-chevron-down" } else { "ui-chevron-right" },
                11.0,
                theme.modal_text_muted(),
            )
            .help(hint),
        );
    let capture = matched.filter(|_| !open).map(|(_, m)| {
        let here = owned.provider_keys.contains(&m.id);
        col()
            .w_full()
            .px(6.0)
            .pb(6.0)
            .child(model_row(s, theme, rp, tone, &m, here))
    });
    let inside = open.then(|| {
        let tabs = row()
            .w_full()
            .px(12.0)
            .py(6.0)
            .child(
                segmented(
                    &format!("rp-t3k/dtabs/{id}"),
                    theme,
                    &[tr("common.models").to_string(), tr("common.details").to_string()],
                    Some(s.rp_t3k_detail_tab.as_usize()),
                    24.0,
                    |s, i| s.rp_t3k_detail_tab = RpT3kDetailTab::from_usize_clamped(i),
                )
                .label(tr("tone3000.toneSections")),
            )
            .child(spacer());
        col()
            .w_full()
            .child(el().w_full().h(1.0).fill(theme.modal_border()))
            .child(tabs)
            .child(if s.rp_t3k_detail_tab == RpT3kDetailTab::Details {
                details(theme, tone)
            } else {
                models(s, theme, rp, tone, owned)
            })
    });
    col()
        .key(format!("rp-t3k/tone/{id}"))
        .w_full()
        .radius(7.0)
        .fill(set_alpha(theme.modal_bg_raised(), if open { 1.0 } else { 0.55 }))
        .border(
            1.0,
            if open {
                set_alpha(theme.accent(), 0.45)
            } else {
                Color::TRANSPARENT
            },
        )
        .child(head)
        .children(capture)
        .children(inside)
}

pub(super) fn build_tones(s: &AppState, theme: &Theme, rp: &ResourcePickerState) -> El {
    let owned = T3kOwnedIndex::from_state(s);
    col().w_full().gap(4.0).children(
        s.client
            .ext
            .t3k_tones
            .iter()
            .map(|tone| tone_box(s, theme, rp, tone, &owned, None)),
    )
}

/// The tones an audio search found, each with the capture that matched.
pub(super) fn build_matches(s: &AppState, theme: &Theme, rp: &ResourcePickerState) -> El {
    let owned = T3kOwnedIndex::from_state(s);
    col().w_full().gap(4.0).children(
        s.client
            .ext
            .t3k_audio_results
            .iter()
            .map(|m| tone_box(s, theme, rp, &m.tone, &owned, Some((m.score, matched_model(m))))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone() -> Tone3000Tone {
        Tone3000Tone {
            id: "7".into(),
            title: "Plexi".into(),
            creator: "ann".into(),
            gear: "amp".into(),
            models_count: 2,
            downloads: 295_587,
            models: ["1", "2"]
                .map(|id| Tone3000Model {
                    id: id.into(),
                    download_url: "u".into(),
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        }
    }

    fn owned(ids: &[&str]) -> T3kOwnedIndex {
        T3kOwnedIndex {
            pack_counts: [("tone:7".to_string(), ids.len())].into(),
            provider_keys: ids.iter().map(|id| id.to_string()).collect(),
        }
    }

    #[test]
    fn the_gear_only_shows_where_it_can_differ() {
        assert_eq!(meta_text(&tone(), false), "by ann · 2 models · 295,587 downloads");
        assert!(meta_text(&tone(), true).starts_with("amp · by ann"));
    }

    #[test]
    fn a_tone_says_how_much_of_it_is_imported() {
        let tone = tone();
        assert_eq!(imported_text(&tone, &owned(&["1"])).as_deref(), Some("1/2 imported"));
        assert_eq!(imported_text(&tone, &owned(&["1", "2"])).as_deref(), Some("Imported"));
    }

    #[test]
    fn architectures_are_named() {
        assert_eq!(architecture_text("2"), "A2");
        assert_eq!(architecture_text("a1"), "A1");
        assert_eq!(architecture_text(""), "");
    }
}
