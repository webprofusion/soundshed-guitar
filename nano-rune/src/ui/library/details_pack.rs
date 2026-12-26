//! The tabs of an open pack and its Details (`resourceBrowser/libraryPacks.ts`).

use rune::{El, col, el, row, text};

use super::chrome::Ink;
use super::details::{Style, build_card, panel, tab_pair};
use super::listing::{Listing, Pack};
use super::row::LibRow;
use super::row_view::tag_pill;
use super::{Surface, actions, list_mut};
use crate::app_state::AppState;
use crate::i18n::{tr, tr_args};
use crate::theme::{Theme, set_alpha};
use crate::ui::resource_picker::revert_picker;
use crate::ui::widgets::{ButtonLook, skinned_button};

/// The Models and Details tabs under an open pack's header. Create blend stands at their far end while
/// the models are listed.
pub fn build_pack_tabs(s: &AppState, theme: &Theme, on: Surface, all: &Listing, p: &Pack, details: bool) -> El {
    let ink = Ink::on(theme, on);
    let irs = p.rows.iter().filter(|&&i| all.rows[i].resource_type == "ir").count();
    let first = if irs == p.rows.len() {
        tr("common.irs")
    } else if irs > 0 {
        tr("library.modelsIrs")
    } else {
        tr("common.models")
    };
    let key = p.key.clone();
    let blend = if details {
        None
    } else {
        blend_button(s, theme, on, all, p)
    };
    let tabs = tab_pair(
        theme,
        ink,
        on,
        &format!("pack:{}", p.key),
        first,
        tr("common.details"),
        details,
        move |s, second| {
            let l = list_mut(s, on);

            if second {
                l.pack_details.insert(key.clone());
            } else {
                l.pack_details.remove(&key);
            }
        },
    );
    row()
        .w_full()
        .pl(34.0)
        .pr(10.0)
        .py(3.0)
        .gap(8.0)
        .center_y()
        .child(el().grow(1.0).min_w(0.0).child(tabs))
        .children(blend)
}

fn blend_button(s: &AppState, theme: &Theme, on: Surface, all: &Listing, p: &Pack) -> Option<El> {
    let models = actions::blendable(p.rows.iter().map(|&i| &all.rows[i]));

    if !actions::blends_offered(s) || models.len() < 2 {
        return None;
    }

    let (title, key) = (p.title.clone(), p.key.clone());
    Some(skinned_button(
        &format!("{}/pack-blend/{}", on.prefix(), p.key),
        theme,
        &s.assets,
        ButtonLook::Edged,
        None,
        Some(&tr_args("library.createBlend2", &[("count", &models.len())])),
        None,
        24.0,
        11.0,
        false,
        move |s| {
            if on == Surface::Picker {
                revert_picker(s);
            }

            actions::create_blend(s, &title, &key, models.clone());
        },
    ))
}

pub fn build_pack_details(s: &AppState, theme: &Theme, on: Surface, all: &Listing, p: &Pack) -> El {
    let ink = Ink::on(theme, on);
    let st = Style { theme, ink };
    let rows: Vec<&LibRow> = p.rows.iter().map(|&i| &all.rows[i]).collect();
    let lead = rows
        .iter()
        .find(|r| !r.meta("toneId").is_empty())
        .copied()
        .unwrap_or(rows[0]);
    let first = |of: fn(&LibRow) -> &str| rows.iter().map(|r| of(r)).find(|v| !v.is_empty()).unwrap_or("");
    let description = first(|r| r.description.trim());
    let gear = [lead.meta("gear"), lead.meta("tone3000Category"), lead.category.as_str()]
        .into_iter()
        .find(|g| !g.is_empty())
        .unwrap_or("");
    let irs = rows.iter().filter(|r| r.resource_type == "ir").count();
    let noun = if irs == rows.len() {
        tr("common.irs")
    } else if irs > 0 {
        "items"
    } else {
        "models"
    };
    let mut facts = row().w_full().gap(6.0).flex_wrap();

    for (label, value) in [
        (tr("common.gear"), gear.to_string()),
        (tr("library.platform"), lead.meta("platform").to_string()),
        (tr("library.inYourLibrary"), format!("{} {noun}", rows.len())),
        (tr("common.author"), first(|r| r.creator.as_str()).to_string()),
    ] {
        if !value.is_empty() {
            facts = facts.child(
                row()
                    .h(22.0)
                    .px(8.0)
                    .gap(5.0)
                    .center_y()
                    .radius(5.0)
                    .fill(set_alpha(ink.text, 0.06))
                    .child(text(label).font(theme.ui_font(10.5, 400.0)).color(ink.muted))
                    .child(text(value).font(theme.ui_font(10.5, 600.0)).color(ink.text)),
            );
        }
    }

    let mut tags: Vec<&String> = Vec::new();

    for t in rows.iter().flat_map(|r| r.tags.iter()) {
        if !tags.contains(&t) {
            tags.push(t);
        }
    }

    let tag_line = if tags.is_empty() {
        text(tr("common.noTags"))
            .font(theme.ui_font(10.5, 400.0))
            .color(ink.muted)
    } else {
        row().w_full().gap(5.0).flex_wrap().children(
            tags.iter()
                .map(|t| tag_pill(s, theme, on, format!("{}/ptag/{}/{t}", on.prefix(), p.key), t))
                .collect::<Vec<_>>(),
        )
    };
    let open = actions::tone_of(lead)
        .filter(|_| s.client.ext.feature_enabled("onlineTones"))
        .map(|tone| {
            let help = tr_args("library.openOnTheTone3000Tab", &[("title", &tone.title)]);
            row().child(
                skinned_button(
                    &format!("{}/pack-t3k/{}", on.prefix(), p.key),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("library.openOnTone3000")),
                    None,
                    26.0,
                    11.0,
                    false,
                    move |s| actions::open_tone(s, tone.clone()),
                )
                .help(help),
            )
        });
    let body = col()
        .w_full()
        .gap(9.0)
        .children(build_card(s, theme, ink, on, lead, true))
        .children(open)
        .child(facts)
        .child(
            st.value(if description.is_empty() {
                tr("common.noDescriptionProvided")
            } else {
                description
            })
            .w_full(),
        )
        .child(tag_line);
    panel(theme, ink, format!("{}/pack-details/{}", on.prefix(), p.key), body)
}
