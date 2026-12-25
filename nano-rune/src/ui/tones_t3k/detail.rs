//! A tone's page: its picture, what it is, and what can be done with it (`pageMarkup` of
//! `tone3000TonePage.ts`). The description, the models and the rows are in the modules beside.

use super::hero::{Face, byline, favourite_pill, pill_button, stats};
use super::*;
use crate::app_state::T3kMode;
use crate::model_ext::{PendingBlendImport, Tone3000Model, tone3000_import_request};
use crate::ui::scroll_bar::ScrollBar;

const INK: u32 = 0xFFFFFFFF;

/// "4 Sept 2026" from an ISO date; the date as it came when it is something else.
fn published_text(iso: &str) -> String {
    const MONTHS: [&str; 12] = [
        "tone3000.jan",
        "tone3000.feb",
        "tone3000.mar",
        "tone3000.apr",
        "tone3000.may",
        "tone3000.jun",
        "tone3000.jul",
        "tone3000.aug",
        "tone3000.sep",
        "tone3000.oct",
        "tone3000.nov",
        "tone3000.dec",
    ];
    let day = iso.split(['T', ' ']).next().unwrap_or(iso);
    let mut parts = day.split('-').map(|p| p.parse::<usize>().ok());

    match (parts.next().flatten(), parts.next().flatten(), parts.next().flatten()) {
        (Some(year), Some(month @ 1..=12), Some(date)) => {
            format!("{date} {} {year}", tr(MONTHS[month - 1]))
        }
        _ => day.to_string(),
    }
}

/// The ticked models of a tone that can be downloaded.
pub(super) fn ticked<'a>(s: &AppState, tone: &'a Tone3000Tone) -> Vec<&'a Tone3000Model> {
    tone.models
        .iter()
        .filter(|m| s.tones_t3k_selected_models.contains(&m.id) && !m.download_url.is_empty())
        .collect()
}

fn back_label(s: &AppState) -> String {
    let to = |name: &str| tr_args("common.backTo", &[("cleanCurrent", &name)]);

    if let Some(previous) = s.client.ext.t3k_tone_stack.last() {
        return to(match previous.title.trim() {
            "" => tr("tone3000.theLastTone"),
            title => title,
        });
    }

    match (s.tones_t3k_mode, &s.t3k_creator_filter) {
        (T3kMode::Discover, _) => tr("tone3000.backToDiscover").to_string(),
        (T3kMode::Audio, _) => tr("tone3000.backToAudioMatches").to_string(),
        (T3kMode::Favorites, _) => tr("tone3000.backToFavourites").to_string(),
        (T3kMode::Search, Some((_, label))) => to(label),
        (T3kMode::Search, None) => tr("tone3000.backToResults").to_string(),
    }
}

fn go_back(s: &mut AppState) {
    s.tones_t3k_selected_models.clear();
    s.t3k_desc_expanded = false;

    let Some(previous) = s.client.ext.t3k_tone_stack.pop() else {
        s.client.ext.t3k_selected_tone = None;
        return;
    };
    tick_missing(s, &previous);
    s.client.ext.t3k_selected_tone = Some(previous.clone());
    s.client.ext.t3k_related = Default::default();

    if previous.models.is_empty() {
        let id = previous.id.clone();
        s.client.ext.t3k_models_loading_for = id.clone();
        s.client.ext.t3k_models_pending.insert(id.clone(), 1);
        s.proto.fetch_tone3000_models(&s.client, &id);
    }
}

fn import_ticked(s: &mut AppState, tone: &Tone3000Tone) {
    let models: Vec<Tone3000Model> = ticked(s, tone).into_iter().cloned().collect();
    let rt = if is_ir_tone(tone) { "ir" } else { "nam" };

    for m in &models {
        s.proto.send(
            "importRemoteResource",
            tone3000_import_request(tone, m, rt, &format!("t3k-imp-{}", m.id)),
        );
    }

    s.client
        .set_toast(tr_args("tone3000.queuedTone3000Imports", &[("count", &models.len())]));
}

/// Imports the ticked models; the blend editor opens with them when the last has arrived.
fn blend_ticked(s: &mut AppState, tone: &Tone3000Tone) {
    let mut expected = std::collections::HashSet::new();

    for m in ticked(s, tone) {
        let request_id = format!("t3k-blend-{}", m.id);
        s.proto.send(
            "importRemoteResource",
            tone3000_import_request(tone, m, "nam", &request_id),
        );
        expected.insert(request_id);
    }

    if expected.is_empty() {
        return;
    }

    s.client.set_toast(tr_args(
        "tone3000.importingModelsBlendEditorWill",
        &[("imported", &expected.len())],
    ));
    s.client.ext.pending_blend_import = Some(PendingBlendImport {
        title: tone.title.clone(),
        category: if tone.gear.is_empty() {
            "amp".to_string()
        } else {
            tone.gear.clone()
        },
        expected_req_ids: expected,
        imported_model_ids: Vec::new(),
        ready: false,
    });
}

/// The chips under the creator: its place on the hot list, what it holds, when it was published,
/// and whether it is in the library.
fn facts(s: &AppState, theme: &Theme, tone: &Tone3000Tone, status: &str) -> El {
    let chip = |label: String, tint: Option<Color>| {
        let (fill, border, ink, weight) = match tint {
            Some(c) => (set_alpha(c, 0.28), set_alpha(c, 0.8), INK, 700.0),
            None => (argb(0x14FFFFFF), argb(0x38FFFFFF), 0xC7FFFFFF, 400.0),
        };

        el().px(9.0)
            .py(3.0)
            .radius(11.0)
            .fill(fill)
            .border(1.0, border)
            .child(text(label).font(theme.ui_font(11.0, weight)).color(argb(ink)))
    };
    let rank = s
        .client
        .ext
        .t3k_discover_tones
        .iter()
        .position(|t| t.id == tone.id)
        .map(|at| tr_args("tone3000.onTheHotList", &[("rank", &(at + 1))]));
    row()
        .w_full()
        .gap(6.0)
        .center_y()
        .flex_wrap()
        .children(rank.map(|r| chip(r, Some(theme.accent()))))
        .child(chip(describe_t3k_contents(tone), None))
        .children((!tone.published_at.is_empty()).then(|| {
            chip(
                tr_args(
                    "common.published",
                    &[("published", &published_text(&tone.published_at))],
                ),
                None,
            )
        }))
        .children((status != "none").then(|| {
            chip(
                if status == "imported" {
                    format!("✓ {}", tr("library.inYourLibrary"))
                } else {
                    tr("tone3000.partlyInYourLibrary").to_string()
                },
                Some(theme.success()),
            )
        }))
}

fn actions(s: &AppState, theme: &Theme, tone: &Tone3000Tone) -> El {
    let count = ticked(s, tone).len();
    let is_ir = is_ir_tone(tone);
    let importing = import::is_importing(s, &tone.id);
    let off = count == 0 || importing;
    let label = if importing {
        tr("common.importing4").to_string()
    } else if tone.models.is_empty() {
        tr("common.import2").to_string()
    } else {
        tr_args(
            "tone3000.import",
            &[("count", &tr_args("library.modelCount", &[("count", &count)]))],
        )
    };
    let models = if tone.models.is_empty() {
        tone.models_count
    } else {
        tone.models.len()
    };
    let (all, blended, url) = (tone.clone(), tone.clone(), tone.url.clone());
    row()
        .w_full()
        .pt(8.0)
        .gap(10.0)
        .center_y()
        .flex_wrap()
        .child(pill_button(
            s,
            theme,
            "t3k/det-imp",
            Face::Solid,
            None,
            &label,
            "",
            off,
            move |s| import_ticked(s, &all),
        ))
        .children((!is_ir && models > 1).then(|| {
            pill_button(
                s,
                theme,
                "t3k/det-blend",
                Face::Glass,
                None,
                tr("tone3000.importCreateBlend"),
                tr("tone3000.importTheSelectedModelsAnd"),
                off,
                move |s| blend_ticked(s, &blended),
            )
        }))
        .children(favourite_pill(s, theme, "t3k/det-fav", tone))
        .children((!url.is_empty()).then(|| {
            pill_button(
                s,
                theme,
                "t3k/det-web",
                Face::Glass,
                None,
                &format!("{} ↗", tr("common.tone30002")),
                tr("tone3000.openThisToneOnTone3000"),
                false,
                move |s| s.proto.open_url(&url),
            )
        }))
}

fn banner(s: &AppState, theme: &Theme, tone: &Tone3000Tone, owned: &T3kOwnedIndex) -> El {
    let status = owned.import_status(tone);
    let cover_size = 220.0;
    let cover = (s.viewport[0] >= 760.0).then(|| {
        let frame = el().size(cover_size, cover_size);

        let art = match s.assets.remote_image(&tone.thumbnail_url, cover_size * 2.0) {
            Some(px) => frame.pixels_fit(&px, SurfaceFit::Fill),
            None => frame.center().fill(set_alpha(theme.accent(), 0.22)).child(
                text(tone_initials(&tone.title))
                    .font(theme.title_font(44.0))
                    .color(argb(0xAAFFFFFF)),
            ),
        };

        el().size(cover_size, cover_size)
            .radius(12.0)
            .clip_rounded(12.0)
            .child(art)
    });
    let format = if is_ir_tone(tone) { "IR" } else { "NAM" };

    let title = match tone.title.trim() {
        "" => tr("common.untitledTone2"),
        title => title,
    };

    let words = col()
        .grow(1.0)
        .w(0.0)
        .min_w(0.0)
        .gap(8.0)
        .child(
            text(format!("{} · {format}", describe_t3k_gear(&tone.gear)).to_uppercase())
                .key("t3k/kicker")
                .font(theme.ui_font(10.0, 700.0).tracking(1.4))
                .color(theme.accent()),
        )
        .child(
            text(title)
                .key("t3k/det-title")
                .font(theme.title_font(28.0))
                .color(argb(INK))
                .w_full()
                .wrap(),
        )
        .child(byline(s, theme, "t3k/det-creator", tone))
        .child(facts(s, theme, tone, status))
        .child(stats(theme, tone))
        .child(actions(s, theme, tone));
    // The picture again, faint, behind the whole banner.
    let backdrop = s.assets.remote_image(&tone.thumbnail_url, 64.0).map(|px| {
        el().absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .opacity(0.4)
            .pixels_fit(&px, SurfaceFit::Fill)
    });
    el().w_full()
        .radius(14.0)
        .clip_rounded(14.0)
        .fill(argb(0xFF14141A))
        .border(1.0, theme.border())
        .children(backdrop)
        .child(el().absolute(0.0, 0.0).w_full().h_full().linear_gradient(
            std::f32::consts::FRAC_PI_2,
            [(0.0, argb(0xF008080C)), (1.0, argb(0x9008080C))],
        ))
        .child(
            row()
                .w_full()
                .px(28.0)
                .py(24.0)
                .gap(26.0)
                .center_y()
                .children(cover)
                .child(words),
        )
}

pub(super) fn build_tone_detail_page(s: &AppState, theme: &Theme, tone: &Tone3000Tone) -> El {
    let owned = T3kOwnedIndex::from_state(s);
    let back = row()
        .key("t3k/back")
        .role("button")
        .focusable(true)
        .h(28.0)
        .px(12.0)
        .gap(6.0)
        .center_y()
        .radius(14.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(go_back)
        .child(icon_el(&s.assets, "ui-prev", 11.0, theme.text()))
        .child(
            text(back_label(s))
                .font(theme.ui_font(12.0, 600.0))
                .color(theme.text())
                .truncate(),
        );
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .key(format!("t3k/tone/{}", tone.id))
        .scroll_with_bar(theme)
        .padding(16.0)
        .gap(18.0)
        .child(row().w_full().child(back))
        .child(banner(s, theme, tone, &owned))
        .child(detail_body::build_columns(s, theme, tone, &owned))
        .children(detail_related::build_rows(s, theme, tone, &owned))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_written_with_its_month() {
        assert_eq!(
            published_text("2026-09-04T10:00:00Z"),
            format!("4 {} 2026", tr("tone3000.sep"))
        );
        assert_eq!(published_text("last week"), "last");
        assert_eq!(published_text("2026-13-04"), "2026-13-04");
    }
}
