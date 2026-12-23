//! A tone as a card of the results, and as a poster of the "More from" and "Similar tones" rows
//! (`tone3000ResultCards.ts`, `posterMarkup` of `tone3000TonePage.ts`).

use super::*;
use crate::model_ext::Tone3000Model;

/// The capture an audio search matched in a tone.
pub(super) struct Matched<'a> {
    pub model: Tone3000Model,
    pub score: f64,
    pub name: &'a str,
}

fn art(s: &AppState, theme: &Theme, tone: &Tone3000Tone, height: f32, initials: f32) -> El {
    let frame = el().w_full().h(height);

    match s.assets.remote_image(&tone.thumbnail_url, 320.0) {
        Some(px) => frame.pixels_fit(&px, SurfaceFit::Fill),
        None => frame.center().fill(set_alpha(theme.accent(), 0.14)).child(
            text(tone_initials(&tone.title))
                .font(theme.title_font(initials))
                .color(set_alpha(theme.text(), 0.6)),
        ),
    }
}

fn title_of(tone: &Tone3000Tone) -> &str {
    match tone.title.trim() {
        "" => tr("common.untitledTone2"),
        title => title,
    }
}

fn chip(theme: &Theme, label: &str) -> El {
    el().px(7.0)
        .py(2.0)
        .radius(10.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .child(
            text(label)
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.text_secondary()),
        )
}

/// "12 models": the number in the strong ink.
fn stat(theme: &Theme, count: i64, what: &str) -> El {
    row()
        .gap(3.0)
        .center_y()
        .child(
            text(format_compact_count(count))
                .font(theme.ui_font(11.0, 700.0))
                .color(theme.text()),
        )
        .child(
            text(what)
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.text_secondary()),
        )
}

pub(super) fn favourite_button(s: &AppState, theme: &Theme, key: String, tone: &Tone3000Tone) -> El {
    let on = s.client.ext.t3k_favorites_ids.contains(&tone.id);
    let pending = s.client.ext.t3k_favorites_pending.contains(&tone.id);
    let id = tone.id.clone();
    el().key(key)
        .role("button")
        .focusable(true)
        .size(30.0, 28.0)
        .radius(6.0)
        .center()
        .hover_fill(set_alpha(theme.text(), 0.08))
        .cursor(if pending { Cursor::Default } else { Cursor::Pointer })
        .help(if on {
            tr("tone3000.removeFromTone3000Favourites")
        } else {
            tr("tone3000.addToTone3000Favourites")
        })
        .on_press(move |s: &mut AppState| {
            if !s.client.ext.t3k_favorites_pending.contains(&id) {
                s.proto.toggle_tone3000_favorite(&mut s.client, &id);
            }
        })
        .child(icon_el(
            &s.assets,
            if on { "ui-heart-filled" } else { "ui-heart" },
            13.0,
            if on {
                theme.preset_favorite()
            } else {
                theme.text_secondary()
            },
        ))
}

/// One card of the results. `matched` is the capture an audio search found in the tone.
pub(super) fn build_result_card(
    s: &AppState,
    theme: &Theme,
    tone: &Tone3000Tone,
    owned: &T3kOwnedIndex,
    matched: Option<Matched>,
) -> El {
    let id = &tone.id;
    let status = owned.import_status(tone);
    let importing = import::is_importing(s, id);

    let status_text = match status {
        "imported" => tr("common.imported2"),
        "partial" => tr("tone3000.partial"),
        _ => "",
    };

    let pill = |label: String, color: Color| {
        el().px(7.0)
            .py(2.0)
            .radius(10.0)
            .fill(set_alpha(color, 0.2))
            .child(text(label).font(theme.ui_font(9.0, 700.0).tracking(0.5)).color(color))
    };
    let header = row()
        .w_full()
        .gap(8.0)
        .items_start()
        .child(
            text(title_of(tone))
                .font(theme.title_font(13.0))
                .color(theme.text())
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .wrap(),
        )
        .children(matched.as_ref().map(|m| {
            let percent = (m.score * 100.0).clamp(0.0, 100.0).round() as i32;
            pill(tr_args("tone3000.match2", &[("pct", &percent)]), theme.accent())
        }))
        .children((!status_text.is_empty()).then(|| pill(status_text.to_uppercase(), theme.success())));
    let gear = if tone.gear.is_empty() { "tone" } else { &tone.gear };
    let platform = if is_ir_tone(tone) { "IR" } else { "NAM" };
    let creator = if tone.creator.is_empty() {
        "community"
    } else {
        &tone.creator
    };
    let info = col()
        .w_full()
        .grow(1.0)
        .padding(10.0)
        .gap(7.0)
        .child(header)
        .children(matched.as_ref().map(|m| {
            row()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr("tone3000.matchedCapture"))
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.text_secondary()),
                )
                .child(
                    text(m.name)
                        .font(theme.ui_font(10.5, 700.0))
                        .color(theme.text())
                        .grow(1.0)
                        .w(0.0)
                        .min_w(0.0)
                        .truncate(),
                )
        }))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .flex_wrap()
                .child(chip(theme, gear))
                .child(chip(theme, platform))
                .child(chip(theme, &format!("@{creator}"))),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .flex_wrap()
                .child(stat(
                    theme,
                    tone.models_count.max(tone.irs_count) as i64,
                    tr("tone3000.models"),
                ))
                .child(stat(theme, tone.downloads, tr("tone3000.downloads"))),
        );
    let (open, details, taken) = (tone.clone(), tone.clone(), tone.clone());
    let model = matched.as_ref().map(|m| m.model.clone());
    let only = model.clone();
    let import_text = if importing {
        tr("common.importing4")
    } else if matched.is_some() {
        tr("tone3000.importMatch")
    } else if status == "none" {
        tr("common.import2")
    } else {
        tr("common.reImport")
    };
    let foot = row()
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(6.0)
        .center_y()
        .fill(set_alpha(theme.text(), 0.025))
        .children(signed_in(s).then(|| favourite_button(s, theme, format!("t3k/cfav/{id}"), tone)))
        .child(
            skinned_button(
                &format!("t3k/cdet/{id}"),
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.details")),
                None,
                28.0,
                11.0,
                false,
                move |s| open_tone_detail(s, details.clone(), false),
            )
            .grow(1.0),
        )
        .child(
            skinned_button(
                &format!("t3k/cimp/{id}"),
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(import_text),
                None,
                28.0,
                11.0,
                importing,
                move |s| match &only {
                    Some(model) => import::import_model(s, &taken, model),
                    None => import::import_tone(s, &taken),
                },
            )
            .grow(1.0),
        );
    let card = col()
        .key(format!("t3k/card/{id}"))
        .grow(1.0)
        .w(0.0)
        .min_w(0.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| open_tone_detail(s, open.clone(), false))
        .child(art(s, theme, tone, 128.0, 24.0))
        .child(info)
        .child(el().w_full().h(1.0).fill(theme.border()))
        .child(foot);
    crate::ui::library::row_view::draggable(card, import::drag_of(tone, model.as_ref()))
}

/// A tone of the rows under a tone's page: opening it goes a page deeper.
pub(super) fn build_poster(s: &AppState, theme: &Theme, tone: &Tone3000Tone, owned: &T3kOwnedIndex, strip: &str) -> El {
    let open = tone.clone();
    let kept = owned.import_status(tone) != "none";
    let cover = el()
        .w_full()
        .h(110.0)
        .child(art(s, theme, tone, 110.0, 24.0))
        .children(kept.then(|| {
            el().absolute(142.0, 6.0)
                .size(20.0, 20.0)
                .radius(10.0)
                .center()
                .fill(theme.success())
                .help(tr("library.inYourLibrary"))
                .child(icon_el(&s.assets, "ui-check", 10.0, argb(0xFFFFFFFF)))
        }));
    let words = col()
        .w_full()
        .px(10.0)
        .pt(8.0)
        .pb(10.0)
        .gap(4.0)
        .child(
            text(title_of(tone))
                .font(theme.ui_font(12.0, 700.0))
                .color(theme.text())
                .w_full()
                .max_lines(2),
        )
        .child(
            text(format!(
                "{} · ↓ {}",
                describe_t3k_gear(&tone.gear),
                format_compact_count(tone.downloads)
            ))
            .font(theme.ui_font(10.5, 400.0))
            .color(theme.text_muted())
            .truncate(),
        );
    let poster = col()
        .key(format!("t3k/poster/{strip}/{}", tone.id))
        .role("button")
        .focusable(true)
        .w(168.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .help(title_of(tone).to_string())
        .on_press(move |s: &mut AppState| open_tone_detail(s, open.clone(), true))
        .child(cover)
        .child(words);
    crate::ui::library::row_view::draggable(poster, import::drag_of(tone, None))
}
